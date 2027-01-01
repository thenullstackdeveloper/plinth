//! Use cases = inbound ports. Thin functions that orchestrate the domain and the
//! outbound ports. The UI layer (in a later phase) calls these entry points; it
//! never touches the ports or the domain directly.

use std::time::Duration;

use plinth_domain::theme::Tone;
use plinth_domain::{
    limits, Action, Activity, AfterPress, AppAction, Component, ComponentId, DeckId, DeckIndex,
    DomainError, Gesture, ImageRef, KeyChord, LauncherName, Level, MemoryUnit, NavIntent,
    NavTransition, PanelToggle, Reading, Refusal, RuntimeState, Source, Template, Theme,
    ThemeOverrides, TokenPath, TokenValue, ViewKey, Visible, WidgetUse, WidgetValue, STYLE_TOKENS,
};

use crate::dto::{
    ActionKind, ActiveView, ComponentView, Crumb, CurrentView, GestureView, PageView, RenderState,
    WidgetUnit, WidgetValueView, WidgetView,
};
use crate::plan::{compile, run_plan, Op};
use crate::ports::{
    Background, Clock, GameKeybindProvider, InputSender, KeyEvent, KeyStateReader, LoopJob,
    ProviderError, ResolveError, SystemReadings, TemplateError, TemplateSource,
};
use crate::theme_css::{css_value, override_vars, theme_vars};
use crate::widgets::{look_key, NoWidgets, PartKind, Shape, WidgetCard, Widgets};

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

/// What a press did: how the view changed, whether the host must close
/// the app, whether it must flip the mouse guard, and the launcher it must
/// open. The engine never closes, flips or opens anything.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Outcome {
    pub transition: NavTransition,
    pub quit: bool,
    /// Whether a permitted `app.toggle_mouse_guard` was applied, for the
    /// host to flip and save the setting.
    pub toggle_mouse_guard: bool,
    /// The launcher a permitted `app.launch` names, for the host to open
    /// once the panel is let go.
    pub launch: Option<LauncherName>,
}

/// Press — the one use case of a press on a component, by any gesture.
///
/// The button is pressed as it shows for the last reading of its source
/// ([`Component::faced`]); a button with no tap has no gesture.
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
/// `app.launch` goes through the same gate and sends nothing: the outcome
/// names its launcher, and the host opens it.
///
/// A gesture on a button of the page of a folder that sends keys and
/// changes nothing (a game, key or steps action) then does what the
/// folder's `after_press` says, once its keys went out. One whose `steps`
/// change the view does not.
///
/// A button that keeps something running (`RuntimeState::active`) stops
/// it with any gesture it has, instead of firing that gesture's action, and
/// the lock never refuses that. A `hold` puts its chord down, the modifiers
/// [`limits::MODIFIER_SETTLE`] before the key, leaves it there and takes
/// note of it. A `loop` compiles one round of its body, refused as a
/// sequence would be before anything starts, hands it to `background`
/// with its `every`, sends nothing itself and takes note of it. A `repeat`
/// does the same with its keys for [`Gesture::Down`], the pointer going
/// down on it, which starts it over if it already runs, until
/// [`release_repeat`]; a tap on it, as Enter or Space make, sends its keys
/// once and starts nothing. None of them ever does a folder's
/// `after_press`. A press that puts the lock on stops everything that
/// runs, as [`release_all`] does.
///
/// A button that shows `self.toggle` switches its state
/// ([`RuntimeState::switch_toggle`]) only when its tap went out: not when
/// the lock refuses it, a key fails to go out, it only stops what the
/// button runs, or by another gesture. The button of the lock and that of the
/// mouse guard never do: what they show is what they turn ([`reading_now`]).
// What was pressed, how and where, then the state and the four ports, each
// by name: grouping them would only hide which one a caller passes.
#[allow(clippy::too_many_arguments)]
pub fn press<I, P, C, B>(
    component: &ComponentId,
    gesture: Gesture,
    seen: &ViewKey,
    template: &Template,
    state: &mut RuntimeState,
    input: &I,
    provider: &P,
    clock: &C,
    background: &B,
) -> Result<Outcome, AppError>
where
    I: InputSender,
    P: GameKeybindProvider,
    C: Clock,
    B: Background + ?Sized,
{
    // A key an earlier send could not let go: if it does not go up now either,
    // it is tried again, and this press goes on.
    let _ = input.retry();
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
    let component = &component.faced(state.reading(&component.id));

    let action = component.action_for(gesture).ok_or(Refusal::NoGesture)?;
    let nothing = Outcome {
        transition: NavTransition::None,
        quit: false,
        toggle_mouse_guard: false,
        launch: None,
    };

    // What the button keeps running stops with any of its gestures, through
    // the lock too: letting a key go is always safe. The pointer going down
    // again on a repeat starts it over instead: its lift may have been lost.
    if state.active().contains_key(&component.id) && gesture != Gesture::Down {
        stop(&component.id, state, input, clock, background)?;
        return Ok(nothing);
    }

    // The lock, as the button's rule for this gesture says, before anything
    // is compiled: a key it blocks sends nothing.
    let rule = component.lock_rule_for(gesture);
    if !state.lock_allows(rule) {
        return Err(Refusal::LockEngaged.into());
    }

    if let Action::Hold(keys) = action {
        // `build` keeps a hold to a single chord.
        let chord = keys.steps()[0].clone();
        hold_down(&chord, input, clock)?;
        state.set_active(component.id.clone(), Activity::Holding { chord, missed: 0 });
        return Ok(nothing);
    }

    if let (Action::Repeat(repeat), Gesture::Down) = (action, gesture) {
        // Its keys, sent at once and over and over by the background until
        // the pointer lifts. A tap sends them once, below.
        let plan = compile(action, rule, provider, state, template)?;
        background.start(
            component.id.clone(),
            LoopJob {
                plan,
                every: repeat.every,
            },
        );
        state.set_active(component.id.clone(), Activity::Repeating);
        return Ok(nothing);
    }

    if let Action::Loop(looped) = action {
        // One round of its body, compiled now so a body that cannot go
        // through starts nothing; the background sends it over and over.
        let plan = compile(action, rule, provider, state, template)?;
        background.start(
            component.id.clone(),
            LoopJob {
                plan,
                every: looped.every,
            },
        );
        state.set_active(component.id.clone(), Activity::Looping);
        return Ok(nothing);
    }

    // The split by step is the security guarantee: an app step only
    // mutates the `RuntimeState` (never injects keys); a game or key step
    // only emits keys (never touches navigation). `compile` refuses before
    // anything is sent; every app action goes through the one lock gate,
    // quitting too.
    let mut plan = compile(action, rule, provider, state, template)?;
    plan.on_success
        .extend(after_press(&visible, component, action, state, template));
    let was_locked = state.is_locked();
    let outcome = run_plan(&plan, state, template, input, clock)?;
    // A button of two states switches once its tap went out.
    // The lock and the mouse guard say themselves whether they are on: their
    // taps are not counted.
    let toggles = matches!(&component.show, Some(show) if show.source == Source::SelfToggle)
        && component.panel_toggle().is_none();
    if gesture == Gesture::Tap && toggles {
        state.switch_toggle(&component.id);
    }
    if state.is_locked() && !was_locked {
        let stopped = stop_everything(state, input, clock, background);
        // The lock is on whatever happens to a key of before.
        let _ = input.retry();
        stopped?;
    }
    Ok(outcome)
}

/// ReleaseAll — stops everything the buttons keep running, button by
/// button in the order of their ids: every held chord goes up, its key
/// first and its modifiers [`limits::MODIFIER_SETTLE`] later, and every
/// loop is told to stop. What ran is forgotten even if a key does not go
/// up; the first such error is returned once all were tried. A key that did
/// not go up, now or before, is tried once more at the end. The lock, a
/// new template and the end of Plinth call it.
pub fn release_all<I, C, B>(
    state: &mut RuntimeState,
    input: &I,
    clock: &C,
    background: &B,
) -> Result<(), AppError>
where
    I: InputSender,
    C: Clock,
    B: Background + ?Sized,
{
    let stopped = stop_everything(state, input, clock, background);
    let retried = input.retry().map_err(AppError::from);
    stopped.and(retried)
}

/// Stops everything the buttons keep running, as [`release_all`] says, without
/// trying again what did not go up.
fn stop_everything<I, C, B>(
    state: &mut RuntimeState,
    input: &I,
    clock: &C,
    background: &B,
) -> Result<(), AppError>
where
    I: InputSender,
    C: Clock,
    B: Background + ?Sized,
{
    let ids: Vec<ComponentId> = state.active().keys().cloned().collect();
    let mut first = Ok(());
    for id in ids {
        let stopped = stop(&id, state, input, clock, background);
        if first.is_ok() {
            first = stopped;
        }
    }
    first
}

/// LoopFailed — forgets the loop or the repeat of `id`, which stopped by
/// itself after a send that failed: the `Background` already let go of
/// what that round put down. Returns whether `id` was looping or
/// repeating, which changes the view; anything else `id` runs now, such as
/// a held key, is kept.
pub fn loop_failed(state: &mut RuntimeState, id: &ComponentId) -> bool {
    if !matches!(
        state.active().get(id),
        Some(Activity::Looping | Activity::Repeating)
    ) {
        return false;
    }
    state.clear_active(id);
    true
}

/// ReleaseRepeat — the pointer that went down on `component` lifted, left
/// it or was cancelled: its repeat is told to stop and forgotten. Returns
/// whether it was repeating, which changes the view. Anything else the
/// button runs, a loop or a held key, stays: only a gesture stops it.
pub fn release_repeat<B>(component: &ComponentId, state: &mut RuntimeState, background: &B) -> bool
where
    B: Background + ?Sized,
{
    if state.active().get(component) != Some(&Activity::Repeating) {
        return false;
    }
    background.stop(component);
    state.clear_active(component);
    true
}

/// StopRepeats — every repeat is told to stop and forgotten, in the order
/// of their ids, for a lift the UI may have lost: the last finger left the
/// panel. Loops and held keys stay. Returns whether one was repeating,
/// which changes the view.
pub fn stop_repeats<B>(state: &mut RuntimeState, background: &B) -> bool
where
    B: Background + ?Sized,
{
    let repeating: Vec<ComponentId> = state
        .active()
        .iter()
        .filter(|(_, activity)| **activity == Activity::Repeating)
        .map(|(id, _)| id.clone())
        .collect();
    for id in &repeating {
        background.stop(id);
        state.clear_active(id);
    }
    !repeating.is_empty()
}

/// How many readings in a row must see the key of a `hold` up before
/// [`check_held`] forgets it: one alone may be the moment right after the
/// key went down.
const UP_READINGS_TO_FORGET: u8 = 2;

/// CheckHeld — reads whether the key of every chord a `hold` keeps down is
/// still down, and forgets the ones the user let go on the keyboard, so
/// their buttons stop showing them as on. Only the main key of the chord is
/// read, and only for a button that stops on its key
/// ([`Component::stops_on_key`]). A hold is forgotten once
/// `UP_READINGS_TO_FORGET` readings in a row see its key up; a reading that
/// sees it down starts the count over. Its key is never sent: it is
/// already up, and the sender is told ([`InputSender::forget`]). The
/// modifiers Plinth put down around it go up, in reverse order, so none
/// stays down once nothing holds them; a single key sends nothing. Returns whether it forgot a hold, which changes the view. A
/// hold is forgotten even if its modifiers do not go up; the first such
/// error is returned once every hold was read, and it means a hold was
/// forgotten.
pub fn check_held<R, I>(
    state: &mut RuntimeState,
    template: &Template,
    reader: &R,
    input: &I,
) -> Result<bool, AppError>
where
    R: KeyStateReader + ?Sized,
    I: InputSender,
{
    let watched: Vec<(ComponentId, KeyChord, u8)> = watched_holds(state, template)
        .map(|(id, chord, missed)| (id.clone(), chord.clone(), missed))
        .collect();
    let mut changed = false;
    let mut first = Ok(());
    for (id, chord, missed) in watched {
        if reader.is_down(chord.key()) {
            if missed != 0 {
                state.set_active(id, Activity::Holding { chord, missed: 0 });
            }
        } else if missed + 1 >= UP_READINGS_TO_FORGET {
            state.clear_active(&id);
            changed = true;
            input.forget(&[chord.key()]);
            let released = release_modifiers(&chord, input);
            if first.is_ok() {
                first = released;
            }
        } else {
            state.set_active(
                id,
                Activity::Holding {
                    chord,
                    missed: missed + 1,
                },
            );
        }
    }
    first.map(|()| changed)
}

/// Lets go of the modifiers of `chord`, in reverse order, in one batch,
/// and never its key. Nothing for a single key.
fn release_modifiers<I: InputSender>(chord: &KeyChord, input: &I) -> Result<(), AppError> {
    let modifiers = chord.modifiers();
    if modifiers.is_empty() {
        return Ok(());
    }
    input.emit(
        &modifiers
            .iter()
            .rev()
            .copied()
            .map(KeyEvent::up)
            .collect::<Vec<_>>(),
    )?;
    Ok(())
}

/// Whether [`check_held`] has a key to read: a `hold` is down on a button
/// that stops on its key.
pub fn watches_held_keys(state: &RuntimeState, template: &Template) -> bool {
    watched_holds(state, template).next().is_some()
}

/// The holds [`check_held`] reads: each id, its chord and how many readings
/// in a row saw its key up, for the buttons that stop on their key.
fn watched_holds<'a>(
    state: &'a RuntimeState,
    template: &'a Template,
) -> impl Iterator<Item = (&'a ComponentId, &'a KeyChord, u8)> + 'a {
    state
        .active()
        .iter()
        .filter_map(|(id, activity)| match activity {
            Activity::Holding { chord, missed } => Some((id, chord, *missed)),
            Activity::Looping | Activity::Repeating => None,
        })
        .filter(|(id, _, _)| {
            template
                .find_component(id)
                .is_none_or(Component::stops_on_key)
        })
}

/// Stops what `id` keeps running and forgets it: a held chord goes up, as
/// [`release_chord`] sends it, and a loop is told to stop.
fn stop<I, C, B>(
    id: &ComponentId,
    state: &mut RuntimeState,
    input: &I,
    clock: &C,
    background: &B,
) -> Result<(), AppError>
where
    I: InputSender,
    C: Clock,
    B: Background + ?Sized,
{
    match state.clear_active(id) {
        Some(Activity::Holding { chord, .. }) => release_chord(&chord, input, clock),
        Some(Activity::Looping | Activity::Repeating) => {
            background.stop(id);
            Ok(())
        }
        None => Ok(()),
    }
}

/// Puts `chord` down and leaves it there: its modifiers in one batch, then
/// its key [`limits::MODIFIER_SETTLE`] later, so a game that reads the
/// keyboard once per frame sees them. If the key does not go down, the
/// modifiers go back up before the error is returned.
fn hold_down<I: InputSender, C: Clock>(
    chord: &KeyChord,
    input: &I,
    clock: &C,
) -> Result<(), AppError> {
    let modifiers = chord.modifiers();
    if !modifiers.is_empty() {
        input.emit(
            &modifiers
                .iter()
                .copied()
                .map(KeyEvent::down)
                .collect::<Vec<_>>(),
        )?;
        clock.sleep(limits::MODIFIER_SETTLE);
    }
    if let Err(error) = input.emit(&[KeyEvent::down(chord.key())]) {
        if !modifiers.is_empty() {
            // The first error wins over a failed release.
            let _ = input.emit(
                &modifiers
                    .iter()
                    .rev()
                    .copied()
                    .map(KeyEvent::up)
                    .collect::<Vec<_>>(),
            );
        }
        return Err(error.into());
    }
    Ok(())
}

/// Lets `chord` go: its key up, then its modifiers up in reverse
/// [`limits::MODIFIER_SETTLE`] later. The modifiers go up even if the key
/// does not; the first error is returned.
fn release_chord<I: InputSender, C: Clock>(
    chord: &KeyChord,
    input: &I,
    clock: &C,
) -> Result<(), AppError> {
    let key = input.emit(&[KeyEvent::up(chord.key())]);
    let modifiers = chord.modifiers();
    let mods = if modifiers.is_empty() {
        Ok(())
    } else {
        clock.sleep(limits::MODIFIER_SETTLE);
        if key.is_err() {
            let _ = input.retry();
        }
        input.emit(
            &modifiers
                .iter()
                .rev()
                .copied()
                .map(KeyEvent::up)
                .collect::<Vec<_>>(),
        )
    };
    key.and(mods).map_err(AppError::from)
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
        Action::App(_) | Action::Hold(_) | Action::Loop(_) | Action::Repeat(_) => false,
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
        Action::Game(_)
        | Action::Keys(_)
        | Action::Hold(_)
        | Action::Loop(_)
        | Action::Repeat(_) => true,
        Action::Sequence(sequence) => {
            let mut trial = state.clone();
            sequence
                .apps()
                .all(|app| trial.apply(app, template, rule).is_ok())
        }
    }
}

/// The most places [`can_unlock`] looks at. A template with folders that open one
/// another while locked has more ways through them than there is time for.
const MOST_PLACES: usize = 500;

/// CanUnlock — whether somebody at the panel in `state`, locked, could get to a
/// button that unlocks it: on the view on screen, in the sidebar, or wherever the
/// swipes and the buttons the lock lets through lead, one after the other. Each
/// move is one a press would make: compiled as [`press`] does, with the keys of
/// the game in `provider`. A button whose tap changes with what it shows does not
/// count, since it may show something else by then. Where there is too much to
/// look at ([`MOST_PLACES`]), it says no.
pub fn can_unlock<P: GameKeybindProvider>(
    state: &RuntimeState,
    template: &Template,
    provider: &P,
) -> bool {
    let mut places = vec![state.clone()];
    let mut next = 0;
    while next < places.len() && next < MOST_PLACES {
        let here = places[next].clone();
        next += 1;
        let Some(visible) = template.visible(&here.nav().current()) else {
            continue;
        };
        let mut led_to = Vec::new();
        for intent in [NavIntent::NextPage, NavIntent::PrevPage] {
            let mut there = here.clone();
            if navigate(&mut there, template, &intent).is_ok() {
                led_to.push(there);
            }
        }
        let page = visible.page().components();
        for button in page.iter().chain(&template.sidebar().components) {
            let faces = button.show.iter().flat_map(|show| &show.faces);
            let tap_changes = faces.clone().any(|face| face.tap.is_some());
            for (gesture, action) in button.actions() {
                if gesture == Gesture::Tap && tap_changes {
                    continue;
                }
                if matches!(action, Action::App(AppAction::ToggleLock)) {
                    return true;
                }
                let rule = button.lock_rule_for(gesture);
                if !here.lock_allows(rule) {
                    continue;
                }
                let Ok(plan) = compile(action, rule, provider, &here, template) else {
                    continue;
                };
                let mut there = here.clone();
                let moves = plan.ops.iter().filter_map(|timed| match &timed.op {
                    Op::Apply(app @ AppAction::Navigate(_), rule) => Some((app, *rule)),
                    Op::Apply(..) | Op::Emit(_) => None,
                });
                for (app, rule) in moves {
                    // Tried as it was compiled: it goes through.
                    let _ = there.apply(app, template, rule);
                }
                led_to.push(there);
            }
        }
        for there in led_to {
            if !places.iter().any(|place| place.nav() == there.nav()) {
                places.push(there);
            }
        }
    }
    false
}

/// ReadSources — reads the sources of the buttons `due` shows, and keeps
/// each reading in `state`: what the port gives, or `Reading::Unavailable`
/// when it fails. Each method of `readings` is asked once at the most,
/// however many buttons need it: the memory in percent and in GB share one
/// reading. A CPU load with no time measured shows as not read. An id the
/// template does not have, or of a button that shows nothing, is skipped.
/// Returns whether a button shows otherwise, its face or the value its
/// label writes ([`Component::faced`]), which changes the view: a value its
/// label does not write changes nothing. It never sends anything: a reading
/// only chooses what a button shows.
pub fn read_sources<R: SystemReadings + ?Sized>(
    due: &[ComponentId],
    template: &Template,
    state: &mut RuntimeState,
    readings: &R,
) -> bool {
    let mut time = None;
    let mut cpu = None;
    let mut memory = None;
    let mut changed = false;
    for id in due {
        let Some(component) = template.find_component(id) else {
            continue;
        };
        let Some(show) = &component.show else {
            continue;
        };
        let reading = match &show.source {
            // Not read: it changes on a tap.
            Source::SelfToggle => continue,
            Source::Clock(_) => time
                .get_or_insert_with(|| readings.local_time().map(Reading::Time))
                .clone()
                .unwrap_or(Reading::Unavailable),
            // No time measured since the last reading shows as not read.
            Source::SystemCpu => match cpu.get_or_insert_with(|| readings.cpu_load()) {
                Ok(Some(load)) => Reading::Percent((*load).min(100)),
                Ok(None) | Err(_) => Reading::Unavailable,
            },
            Source::SystemMemory(unit) => match memory.get_or_insert_with(|| readings.memory()) {
                Ok(memory) => match unit {
                    MemoryUnit::Percent => Reading::Percent(memory.percent()),
                    MemoryUnit::Gb => Reading::Gigabytes {
                        tenths: memory.used_tenths_of_gb(),
                    },
                },
                Err(_) => Reading::Unavailable,
            },
        };
        changed |= component.faced(state.reading(id)) != component.faced(Some(&reading));
        state.set_reading(id.clone(), reading);
    }
    changed
}

/// ReadingNow — what `component` shows now: whether the lock or the mouse guard is on, for the button
/// that turns it, and its last reading for any other.
pub fn reading_now(
    component: &Component,
    state: &RuntimeState,
    mouse_guard: bool,
) -> Option<Reading> {
    match component.panel_toggle() {
        Some(PanelToggle::Lock) => Some(Reading::Toggle(state.is_locked())),
        Some(PanelToggle::MouseGuard) => Some(Reading::Toggle(mouse_guard)),
        None => state.reading(&component.id).cloned(),
    }
}

/// QueryRenderState — projects the current state into a DTO for the UI.
/// `generation` is the host's count of loaded templates, for the image ids.
/// `mouse_guard` is whether the panel keeps the mouse off.
/// Each button is drawn as it shows for what it reads now
/// ([`reading_now`], [`Component::faced`]). Its colours go theme, then its tone (the face's
/// if it gives one, else the button's), then its `style`, the face's over
/// the button's: only the tone and the style are sent with the button. Those
/// of the lock and of the mouse guard go in the `.toggled` colours while they
/// are on, if they write how they are then ([`ThemeOverrides::as_toggled`]).
///
/// It knows no widget: a button with one has its name and a dash
/// ([`query_render_state_with`]).
///
/// [`ThemeOverrides::as_toggled`]: plinth_domain::ThemeOverrides::as_toggled
pub fn query_render_state(
    template: &Template,
    state: &RuntimeState,
    generation: u64,
    mouse_guard: bool,
) -> RenderState {
    query_render_state_with(template, state, generation, mouse_guard, &NoWidgets)
}

/// [`query_render_state`] with the widgets of the buttons, which `widgets`
/// knows: with a level that changes the key, its colours are those of the level,
/// over those of the button, and the button has no picture, which would hide
/// them.
pub fn query_render_state_with(
    template: &Template,
    state: &RuntimeState,
    generation: u64,
    mouse_guard: bool,
    widgets: &dyn Widgets,
) -> RenderState {
    let to_view = |c: &Component| {
        let reading = reading_now(c, state, mouse_guard);
        let is_on = c.panel_toggle().is_some()
            && c.show.is_some()
            && reading == Some(Reading::Toggle(true));
        let c = &c.faced(reading.as_ref());
        let style = template.theme().button_style(c.quits(), c.tone, &c.style);
        let style = if is_on { style.as_toggled() } else { style };
        let card = c.widget.as_ref().and_then(|used| widgets.card(&used.name));
        let card = card.as_deref();
        let widget = c
            .widget
            .as_ref()
            .map(|used| widget_view(&c.id, used, card, &style, template, state));
        let of_level = widget
            .as_ref()
            .zip(c.widget.as_ref())
            .and_then(|(view, used)| level_style(card?, used, view.level, template.theme()));
        let image = c.visual.image.filter(|_| of_level.is_none());
        let style = match &of_level {
            Some(of_level) => style.merged(of_level),
            None => style,
        };
        ComponentView {
            id: c.id.as_str().to_string(),
            row: c.position.row,
            col: c.position.col,
            row_span: c.position.row_span,
            col_span: c.position.col_span,
            label: c.visual.label.clone(),
            sublabel: c.visual.sublabel.clone(),
            icon_id: c.visual.icon.map(|icon| image_id(generation, icon)),
            image_id: image.map(|image| image_id(generation, image)),
            hide_label: c.visual.hide_label,
            style: override_vars(&style),
            action_kind: match c.action {
                None => ActionKind::None,
                Some(Action::App(_)) => ActionKind::App,
                Some(Action::Game(_)) => ActionKind::Game,
                Some(Action::Keys(_)) => ActionKind::Keys,
                Some(Action::Sequence(_)) => ActionKind::Steps,
                Some(Action::Hold(_)) => ActionKind::Hold,
                // A loop's body is a sequence of keys, game actions and waits.
                Some(Action::Loop(_)) => ActionKind::Steps,
                // A repeat sends its keys.
                Some(Action::Repeat(_)) => ActionKind::Keys,
            },
            long_press: c.long_press.as_ref().map(|_| GestureView {
                enabled: is_available(c, Gesture::LongPress, state, template),
            }),
            double_tap: c.double_tap.as_ref().map(|_| GestureView {
                enabled: is_available(c, Gesture::DoubleTap, state, template),
            }),
            enabled: is_available(c, Gesture::Tap, state, template),
            active: state.active().get(&c.id).map(|activity| match activity {
                Activity::Holding { .. } => ActiveView::Holding,
                Activity::Looping => ActiveView::Looping,
                Activity::Repeating => ActiveView::Repeating,
            }),
            widget,
        }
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
        page_transition_ms: template
            .theme()
            .ms("motion.page-transition.duration")
            .unwrap_or(0),
        effects: template.effects(),
        gestures: template.gestures(),
        panel_background_id: template
            .panel_background()
            .map(|background| image_id(generation, background)),
    }
}

/// What the widget of the button `id` shows, `used` as its template says and with
/// the `card` of who has it: what its brain last answered, and the parts of its
/// drawing, over `own`, the colours the button changes of the theme.
fn widget_view(
    id: &ComponentId,
    used: &WidgetUse,
    card: Option<&WidgetCard>,
    own: &ThemeOverrides,
    template: &Template,
    state: &RuntimeState,
) -> WidgetView {
    let look = card.and_then(|card| card.look(used.look.as_ref()));
    let parts = look.into_iter().flat_map(|look| &look.parts);
    let parts = parts
        .filter(|part| !part.on_key)
        .filter_map(|part| {
            let value = match &part.kind {
                PartKind::Colour { from, tone } => {
                    css_value(&colour_of(from, *tone, own, template.theme())?)
                }
                PartKind::Time { default_ms, .. } => format!("{default_ms}ms"),
                // A picture is always of the key.
                PartKind::Image => return None,
            };
            Some((part.id.clone(), value))
        })
        .collect();
    // What was answered is of this widget: another template has another state.
    let answer = state.widgets().get(id).map(|(_, answer)| answer);
    WidgetView {
        look: look.map_or_else(String::new, |look| look_key(&used.name, &look.id)),
        shape: look.map_or(Shape::Square, |look| look.shape),
        level: answer.map_or(Level::Ok, |answer| answer.level),
        numbers: answer
            .map(|answer| answer.numbers.clone())
            .unwrap_or_default(),
        parts,
        value: answer
            .and_then(|answer| answer.value)
            .map(|value| WidgetValueView {
                text: value.text(template.decimal_mark()),
                unit: match value {
                    WidgetValue::Percent(_) => WidgetUnit::Percent,
                    WidgetValue::GigabyteTenths(_) => WidgetUnit::Gigabytes,
                },
            }),
        hide_value: used.hide_value,
    }
}

/// The colours the key of a button that uses `card` as `used` says has with
/// `level`, or `None` if it does not change: always in the alarm, and with the
/// warning only in the looks that say so. They are the parts `key_…`, `text_…`
/// and `border_…` of the level; what the key has while it is touched goes with the
/// first, and its icon and its second text with its text.
fn level_style(
    card: &WidgetCard,
    used: &WidgetUse,
    level: Level,
    theme: &Theme,
) -> Option<ThemeOverrides> {
    let look = card.look(used.look.as_ref())?;
    let level = match level {
        Level::Ok => return None,
        Level::Warn if !look.warn_key => return None,
        Level::Warn => "warn",
        Level::Alarm => "alarm",
    };
    let nothing = ThemeOverrides::default();
    let colour = |token: &str, part: &str, from: Option<&str>| {
        let id = format!("{part}_{level}");
        let part = look.parts.iter().find(|one| one.id.as_str() == id)?;
        let PartKind::Colour { from: own, tone } = &part.kind else {
            return None;
        };
        let token = TokenPath::new(token).ok()?;
        let from = from.map_or(Some(own.clone()), |from| TokenPath::new(from).ok())?;
        Some((token, colour_of(&from, *tone, &nothing, theme)?))
    };
    let [background, text, border, pressed, ..] = STYLE_TOKENS;
    let colours: ThemeOverrides = [
        colour(background, "key", None),
        colour(pressed, "key", Some(pressed)),
        colour(text, "text", None),
        colour(border, "border", None),
    ]
    .into_iter()
    .flatten()
    .collect();
    Some(colours.with_icon_following_text())
}

/// The colour of the token `from` for a part of a widget: that of `tone` in
/// `theme`, whatever the button says; or, without one, that of the button, whose
/// own colours are `own`. `None` if it is not a colour.
fn colour_of(
    from: &TokenPath,
    tone: Option<Tone>,
    own: &ThemeOverrides,
    theme: &Theme,
) -> Option<TokenValue> {
    let toned = tone.map(|tone| theme.tone_style(tone));
    let over = toned.as_ref().unwrap_or(own);
    over.get(from.as_str())
        .or_else(|| theme.get(from.as_str()))
        .filter(|value| matches!(value, TokenValue::Color(_)))
        .cloned()
}

#[cfg(all(test, feature = "testing"))]
mod tests {
    use super::*;
    use crate::plan::{Op, Plan, TimedOp};
    use crate::ports::{KeyEvent, NoBackground};
    use crate::testing::{
        Entry, FailingInputSender, FakeClock, FakeInputSender, FakeKeyState, FakeKeybindProvider,
        FakeKeyboard, RecordingBackground, Timeline,
    };
    use plinth_domain::testing::{ComponentBuilder, TemplateFixture};
    use plinth_domain::{
        limits, ActionCatalog, Activity, FolderId, KeyChord, KeyMacro, PageId, ScanCode, Sequence,
        SidebarSide, Step,
    };
    use std::collections::BTreeMap;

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
            &NoBackground,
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
            query_render_state(&template, &state, 1, false)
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
                quit: false,
                toggle_mouse_guard: false,
                launch: None,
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
                quit: false,
                toggle_mouse_guard: false,
                launch: None,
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
            query_render_state(&template, &state, 1, false)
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
            &NoBackground,
        );

        // The steps go home; the folder's `close` does not run after them.
        assert_eq!(
            outcome.unwrap(),
            Outcome {
                transition: NavTransition::Pop,
                quit: false,
                toggle_mouse_guard: false,
                launch: None,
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
            query_render_state(&template, &state, 1, false)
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

    // --- A held key ---

    const SHIFT: u16 = 42;
    const A: u16 = 30;

    /// A `hold` of `key`, with `modifiers` around it.
    fn hold(modifiers: &[u16], key: u16) -> Action {
        let modifiers = modifiers.iter().copied().map(ScanCode).collect();
        Action::Hold(KeyMacro::new(vec![KeyChord::new(modifiers, ScanCode(key)).unwrap()]).unwrap())
    }

    /// `gesture` on `id` of `template`, seen on the view on screen, with the
    /// keys and the waits going to one timeline: its result and what it
    /// sent and waited.
    fn press_timed(
        template: &Template,
        state: &mut RuntimeState,
        id: &str,
        gesture: Gesture,
    ) -> (Result<Outcome, AppError>, Vec<Entry>) {
        let timeline = Timeline::new();
        let seen = state.nav().current();
        let result = press(
            &ComponentId::new(id),
            gesture,
            &seen,
            template,
            state,
            &timeline,
            &FakeKeybindProvider::new(vec![], ActionCatalog::from_actions([])),
            &timeline,
            &NoBackground,
        );
        (result, timeline.entries())
    }

    fn emit(events: Vec<KeyEvent>) -> Entry {
        Entry::Emit(events)
    }

    fn down(code: u16) -> KeyEvent {
        KeyEvent::down(ScanCode(code))
    }

    fn up(code: u16) -> KeyEvent {
        KeyEvent::up(ScanCode(code))
    }

    /// `run`, a hold of shift+W with Q on its long press and M on its double
    /// tap, `walk`, a hold of A, and the lock in the sidebar.
    fn with_holds() -> Template {
        TemplateFixture::new()
            .page(vec![
                ComponentBuilder::button("run")
                    .tap(hold(&[SHIFT], W))
                    .long_press(keys(Q))
                    .double_tap(keys(M))
                    .build(),
                ComponentBuilder::button("walk")
                    .at(0, 1)
                    .tap(hold(&[], A))
                    .build(),
            ])
            .sidebar(vec![ComponentBuilder::button("lock")
                .tap(Action::App(AppAction::ToggleLock))
                .build()])
            .build()
    }

    fn holding(modifiers: &[u16], key: u16) -> Activity {
        let modifiers = modifiers.iter().copied().map(ScanCode).collect();
        Activity::Holding {
            chord: KeyChord::new(modifiers, ScanCode(key)).unwrap(),
            missed: 0,
        }
    }

    // --- A held key let go by hand ---

    /// `run` holds shift+W and stops on its key, `stay` holds A with
    /// `stop_on_key: false`; both are down, with nothing sent.
    fn held_by_two() -> (Template, RuntimeState) {
        let template = TemplateFixture::new()
            .page(vec![
                ComponentBuilder::button("run")
                    .tap(hold(&[SHIFT], W))
                    .build(),
                ComponentBuilder::button("stay")
                    .at(0, 1)
                    .tap(hold(&[], A))
                    .stop_on_key(false)
                    .build(),
            ])
            .build();
        let mut state = RuntimeState::new(SidebarSide::Right, page_id(0));
        for id in ["run", "stay"] {
            press_timed(&template, &mut state, id, Gesture::Tap)
                .0
                .unwrap();
        }
        (template, state)
    }

    #[test]
    fn a_key_released_by_hand_is_forgotten() {
        let (template, mut state) = held_by_two();
        let reader = FakeKeyState::new();
        let input = FakeInputSender::new();
        let run = ComponentId::new("run");

        // While W reads down, nothing changes.
        assert!(!check_held(&mut state, &template, &reader, &input).unwrap());
        assert_eq!(state.active().get(&run), Some(&holding(&[SHIFT], W)));

        // Two readings in a row with W up forget it; the second says so.
        reader.release(ScanCode(W));
        assert!(!check_held(&mut state, &template, &reader, &input).unwrap());
        assert!(check_held(&mut state, &template, &reader, &input).unwrap());
        assert_eq!(state.active().get(&run), None);
        // Only the key was read, never its modifier.
        assert_eq!(reader.reads(), 3);
        // Once forgotten, a tap holds it again instead of letting it go.
        let (_, sent) = press_timed(&template, &mut state, "run", Gesture::Tap);
        assert_eq!(
            sent,
            vec![
                emit(vec![down(SHIFT)]),
                Entry::Sleep(limits::MODIFIER_SETTLE),
                emit(vec![down(W)]),
            ]
        );
    }

    #[test]
    fn a_chord_released_by_hand_lets_go_of_its_modifiers() {
        let (template, mut state) = held_by_two();
        let reader = FakeKeyState::new();
        let input = FakeInputSender::new();
        reader.release(ScanCode(W));

        // The first up reading sends nothing.
        assert!(!check_held(&mut state, &template, &reader, &input).unwrap());
        assert!(input.recorded().is_empty());
        // The second forgets the hold and lets go of the shift Plinth put
        // down; W, already up, is never sent.
        assert!(check_held(&mut state, &template, &reader, &input).unwrap());
        assert_eq!(input.recorded(), vec![up(SHIFT)]);
        assert!(!state.active().contains_key(&ComponentId::new("run")));
        // Nothing is left to let go: the lock or another tap sends no more
        // of it.
        assert!(!check_held(&mut state, &template, &reader, &input).unwrap());
        assert_eq!(input.recorded(), vec![up(SHIFT)]);
    }

    #[test]
    fn a_key_let_go_by_hand_is_told_to_the_sender() {
        let (template, mut state) = held_by_two();
        let reader = FakeKeyState::new();
        let input = FakeKeyboard::new();

        // A key that is down tells nothing, nor does one reading alone.
        assert!(!check_held(&mut state, &template, &reader, &input).unwrap());
        reader.release(ScanCode(W));
        assert!(!check_held(&mut state, &template, &reader, &input).unwrap());
        assert_eq!(input.forgotten(), []);
        // The one that forgets the hold tells its key, and not its shift, which
        // is sent up.
        assert!(check_held(&mut state, &template, &reader, &input).unwrap());
        assert_eq!(input.forgotten(), [ScanCode(W)]);
        assert_eq!(input.batches(), [vec![up(SHIFT)]]);
        // Once.
        check_held(&mut state, &template, &reader, &input).unwrap();
        assert_eq!(input.forgotten(), [ScanCode(W)]);
    }

    #[test]
    fn a_key_let_go_by_hand_is_told_even_if_its_modifiers_do_not_go_up() {
        let (template, mut state) = held_by_two();
        let reader = FakeKeyState::new();
        let input = FakeKeyboard::new();
        reader.release(ScanCode(W));

        assert!(!check_held(&mut state, &template, &reader, &input).unwrap());
        input.refuse_next(0);
        assert!(check_held(&mut state, &template, &reader, &input).is_err());
        assert_eq!(input.forgotten(), [ScanCode(W)]);
    }

    #[test]
    fn a_key_that_stays_on_is_not_told_to_the_sender() {
        // `stay` holds A with `stop_on_key: false`.
        let (template, mut state) = held_by_two();
        let reader = FakeKeyState::new();
        let input = FakeKeyboard::new();
        reader.release(ScanCode(A));

        for _ in 0..4 {
            assert!(!check_held(&mut state, &template, &reader, &input).unwrap());
        }
        assert_eq!(input.forgotten(), []);
        assert!(input.batches().is_empty());
    }

    #[test]
    fn one_up_reading_is_not_enough() {
        let (template, mut state) = held_by_two();
        let reader = FakeKeyState::new();
        let input = FakeInputSender::new();
        let run = ComponentId::new("run");

        // An up, then a down: the count starts over.
        reader.release(ScanCode(W));
        assert!(!check_held(&mut state, &template, &reader, &input).unwrap());
        assert_eq!(
            state.active().get(&run),
            Some(&Activity::Holding {
                chord: KeyChord::new(vec![ScanCode(SHIFT)], ScanCode(W)).unwrap(),
                missed: 1,
            })
        );
        reader.press(ScanCode(W));
        assert!(!check_held(&mut state, &template, &reader, &input).unwrap());
        assert_eq!(state.active().get(&run), Some(&holding(&[SHIFT], W)));
        // So one more up is not enough either.
        reader.release(ScanCode(W));
        assert!(!check_held(&mut state, &template, &reader, &input).unwrap());
        assert!(state.active().contains_key(&run));
        // The second one in a row is.
        assert!(check_held(&mut state, &template, &reader, &input).unwrap());
        assert!(!state.active().contains_key(&run));
    }

    #[test]
    fn stop_on_key_false_keeps_it() {
        let (template, mut state) = held_by_two();
        let reader = FakeKeyState::new();
        let input = FakeInputSender::new();
        reader.release(ScanCode(A));

        for _ in 0..4 {
            assert!(!check_held(&mut state, &template, &reader, &input).unwrap());
        }
        // Only W of `run` was read, once a check: A never is, and it stays
        // held.
        assert_eq!(reader.reads(), 4);
        assert!(input.recorded().is_empty());
        assert_eq!(
            state.active().get(&ComponentId::new("stay")),
            Some(&holding(&[], A))
        );
        // Its next tap lets it go.
        let (_, sent) = press_timed(&template, &mut state, "stay", Gesture::Tap);
        assert_eq!(sent, vec![emit(vec![up(A)])]);
    }

    #[test]
    fn a_tap_holds_and_the_next_releases() {
        let template = with_holds();
        let mut state = RuntimeState::new(SidebarSide::Right, page_id(0));
        let nothing = Outcome {
            transition: NavTransition::None,
            quit: false,
            toggle_mouse_guard: false,
            launch: None,
        };

        // The first tap puts the modifier down, waits for the game to see
        // it, puts the key down and leaves both there.
        let (result, sent) = press_timed(&template, &mut state, "run", Gesture::Tap);
        assert_eq!(result.unwrap(), nothing);
        assert_eq!(
            sent,
            vec![
                emit(vec![down(SHIFT)]),
                Entry::Sleep(limits::MODIFIER_SETTLE),
                emit(vec![down(W)]),
            ]
        );
        assert_eq!(
            state.active().get(&ComponentId::new("run")),
            Some(&holding(&[SHIFT], W))
        );

        // The next lets them go, the key first.
        let (result, sent) = press_timed(&template, &mut state, "run", Gesture::Tap);
        assert_eq!(result.unwrap(), nothing);
        assert_eq!(
            sent,
            vec![
                emit(vec![up(W)]),
                Entry::Sleep(limits::MODIFIER_SETTLE),
                emit(vec![up(SHIFT)]),
            ]
        );
        assert!(state.active().is_empty(), "{:?}", state.active());

        // A key without modifiers goes down and up alone, without a wait.
        let (_, sent) = press_timed(&template, &mut state, "walk", Gesture::Tap);
        assert_eq!(sent, vec![emit(vec![down(A)])]);
        let (_, sent) = press_timed(&template, &mut state, "walk", Gesture::Tap);
        assert_eq!(sent, vec![emit(vec![up(A)])]);
        assert!(state.active().is_empty());
    }

    #[test]
    fn any_gesture_releases_an_active_hold() {
        let template = with_holds();
        let mut state = RuntimeState::new(SidebarSide::Right, page_id(0));
        let released = vec![
            emit(vec![up(W)]),
            Entry::Sleep(limits::MODIFIER_SETTLE),
            emit(vec![up(SHIFT)]),
        ];
        for gesture in [Gesture::LongPress, Gesture::DoubleTap] {
            press_timed(&template, &mut state, "run", Gesture::Tap)
                .0
                .unwrap();
            // The gesture lets the key go, and sends nothing of its own.
            let (result, sent) = press_timed(&template, &mut state, "run", gesture);
            assert!(result.is_ok(), "{gesture}: {result:?}");
            assert_eq!(sent, released, "{gesture}");
            assert!(state.active().is_empty(), "{gesture}");
            // With nothing held, the gesture fires its own action again.
            let (_, sent) = press_timed(&template, &mut state, "run", gesture);
            let own = if gesture == Gesture::LongPress { Q } else { M };
            assert_eq!(sent, vec![emit(tap_of(own))], "{gesture}");
        }
    }

    #[test]
    fn locking_releases_everything() {
        let template = with_holds();
        let mut state = RuntimeState::new(SidebarSide::Right, page_id(0));
        press_timed(&template, &mut state, "run", Gesture::Tap)
            .0
            .unwrap();
        press_timed(&template, &mut state, "walk", Gesture::Tap)
            .0
            .unwrap();
        assert_eq!(state.active().len(), 2);

        // The lock goes on, and every held key goes up, button by button.
        let (result, sent) = press_timed(&template, &mut state, "lock", Gesture::Tap);
        assert!(result.is_ok(), "{result:?}");
        assert!(state.is_locked());
        assert_eq!(
            sent,
            vec![
                emit(vec![up(W)]),
                Entry::Sleep(limits::MODIFIER_SETTLE),
                emit(vec![up(SHIFT)]),
                emit(vec![up(A)]),
            ]
        );
        assert!(state.active().is_empty(), "{:?}", state.active());

        // A hold goes through the lock, as keys do; the lock going off
        // leaves it held.
        press_timed(&template, &mut state, "walk", Gesture::Tap)
            .0
            .unwrap();
        let (_, sent) = press_timed(&template, &mut state, "lock", Gesture::Tap);
        assert!(!state.is_locked());
        assert_eq!(sent, vec![]);
        assert_eq!(state.active().len(), 1);
    }

    #[test]
    fn release_all_lets_go_of_every_key() {
        let template = with_holds();
        let mut state = RuntimeState::new(SidebarSide::Right, page_id(0));
        press_timed(&template, &mut state, "run", Gesture::Tap)
            .0
            .unwrap();
        press_timed(&template, &mut state, "walk", Gesture::Tap)
            .0
            .unwrap();

        let timeline = Timeline::new();
        release_all(&mut state, &timeline, &timeline, &NoBackground).unwrap();
        assert_eq!(
            timeline.entries(),
            vec![
                emit(vec![up(W)]),
                Entry::Sleep(limits::MODIFIER_SETTLE),
                emit(vec![up(SHIFT)]),
                emit(vec![up(A)]),
            ]
        );
        assert!(state.active().is_empty());

        // Nothing is held any more: a second one sends nothing.
        let timeline = Timeline::new();
        release_all(&mut state, &timeline, &timeline, &NoBackground).unwrap();
        assert_eq!(timeline.entries(), vec![]);
    }

    #[test]
    fn a_hold_never_closes_its_folder() {
        let raid = FolderId::new("raid").unwrap();
        let template = TemplateFixture::new()
            .page(vec![ComponentBuilder::button("open")
                .tap(app(NavIntent::OpenFolder(raid.clone())))
                .build()])
            .folder(
                "raid",
                AfterPress::Close,
                vec![vec![
                    ComponentBuilder::button("run").tap(hold(&[], W)).build(),
                    ComponentBuilder::button("back")
                        .at(0, 1)
                        .tap(app(NavIntent::Back))
                        .build(),
                ]],
            )
            .build();
        let mut state = RuntimeState::new(SidebarSide::Right, page_id(0));
        navigate(&mut state, &template, &NavIntent::OpenFolder(raid)).unwrap();
        let in_raid = state.nav().current();

        // Held and let go, the folder stays open: its button can be tapped again.
        for sent in [vec![emit(vec![down(W)])], vec![emit(vec![up(W)])]] {
            let (result, entries) = press_timed(&template, &mut state, "run", Gesture::Tap);
            assert_eq!(result.unwrap().transition, NavTransition::None);
            assert_eq!(entries, sent);
            assert_eq!(state.nav().current(), in_raid);
        }
    }

    #[test]
    fn a_failed_send_leaves_nothing_held() {
        let template = with_holds();
        let mut state = RuntimeState::new(SidebarSide::Right, page_id(0));
        let pressed = |state: &mut RuntimeState, input: &FailingInputSender| {
            let seen = state.nav().current();
            press(
                &ComponentId::new("run"),
                Gesture::Tap,
                &seen,
                &template,
                state,
                input,
                &FakeKeybindProvider::new(vec![], ActionCatalog::from_actions([])),
                &FakeClock::new(),
                &NoBackground,
            )
        };

        // The key does not go down: its modifier goes back up, and nothing is held.
        let input = FailingInputSender::failing_at(2);
        let result = pressed(&mut state, &input);
        assert!(matches!(result, Err(AppError::Input(_))), "{result:?}");
        assert_eq!(input.batches(), vec![vec![down(SHIFT)], vec![up(SHIFT)]]);
        assert!(state.active().is_empty());

        // Held, the key does not go up: its modifier still does, and it is forgotten.
        let input = FailingInputSender::failing_at(3);
        pressed(&mut state, &input).unwrap();
        assert_eq!(state.active().len(), 1);
        let result = pressed(&mut state, &input);
        assert!(matches!(result, Err(AppError::Input(_))), "{result:?}");
        assert_eq!(
            input.batches(),
            vec![vec![down(SHIFT)], vec![down(W)], vec![up(SHIFT)]]
        );
        assert!(state.active().is_empty());
    }

    // --- A loop ---

    /// A loop of `steps`, a round every `every_ms`.
    fn looping(steps: Vec<Step>, every_ms: u64) -> Action {
        Action::Loop(plinth_domain::action::LoopAction {
            body: Sequence::new(steps).unwrap(),
            every: Duration::from_millis(every_ms),
        })
    }

    /// A step that taps `code`, with `modifiers` around it.
    fn tap_step(modifiers: &[u16], code: u16) -> Step {
        let modifiers = modifiers.iter().copied().map(ScanCode).collect();
        Step::Keys {
            keys: KeyMacro::new(vec![KeyChord::new(modifiers, ScanCode(code)).unwrap()]).unwrap(),
            hold: Duration::ZERO,
        }
    }

    /// `farm`, M on its tap and a loop of Q every second on its double tap;
    /// `spin`, a loop of shift+W, a wait of 100 ms and A every 500 ms on its
    /// tap; `cast`, a loop of a game action no key is bound to; and the lock
    /// in the sidebar.
    fn with_loops() -> Template {
        TemplateFixture::new()
            .page(vec![
                ComponentBuilder::button("farm")
                    .tap(keys(M))
                    .double_tap(looping(vec![tap_step(&[], Q)], 1000))
                    .build(),
                ComponentBuilder::button("spin")
                    .at(0, 1)
                    .tap(looping(
                        vec![
                            tap_step(&[SHIFT], W),
                            Step::Wait(Duration::from_millis(100)),
                            tap_step(&[], A),
                        ],
                        500,
                    ))
                    .build(),
                ComponentBuilder::button("cast")
                    .at(0, 2)
                    .tap(looping(
                        vec![Step::Game(plinth_domain::GameAction(
                            plinth_domain::ActionId::new("v_eject"),
                        ))],
                        500,
                    ))
                    .build(),
            ])
            .sidebar(vec![ComponentBuilder::button("lock")
                .tap(Action::App(AppAction::ToggleLock))
                .build()])
            .build()
    }

    /// `gesture` on `id` of `template`, seen on the view on screen, with its
    /// loops going to `background`: its result and what it sent and waited
    /// itself.
    fn press_looping(
        template: &Template,
        state: &mut RuntimeState,
        id: &str,
        gesture: Gesture,
        background: &RecordingBackground,
    ) -> (Result<Outcome, AppError>, Vec<Entry>) {
        let timeline = Timeline::new();
        let seen = state.nav().current();
        let result = press(
            &ComponentId::new(id),
            gesture,
            &seen,
            template,
            state,
            &timeline,
            &FakeKeybindProvider::new(vec![], ActionCatalog::from_actions([])),
            &timeline,
            background,
        );
        (result, timeline.entries())
    }

    fn at(ms: u64, events: Vec<KeyEvent>) -> TimedOp {
        TimedOp {
            at: Duration::from_millis(ms),
            op: Op::Emit(events),
        }
    }

    #[test]
    fn a_gesture_starts_a_loop_and_the_next_stops_it() {
        let template = with_loops();
        let mut state = RuntimeState::new(SidebarSide::Right, page_id(0));
        let background = RecordingBackground::new();
        let nothing = Outcome {
            transition: NavTransition::None,
            quit: false,
            toggle_mouse_guard: false,
            launch: None,
        };
        let farm = ComponentId::new("farm");

        // The double tap hands one round of its body to the background,
        // sends nothing itself, and takes note of the loop.
        let (result, sent) = press_looping(
            &template,
            &mut state,
            "farm",
            Gesture::DoubleTap,
            &background,
        );
        assert_eq!(result.unwrap(), nothing);
        assert_eq!(sent, vec![]);
        let one_round = LoopJob {
            plan: Plan {
                ops: vec![at(0, tap_of(Q))],
                on_success: vec![],
            },
            every: Duration::from_millis(1000),
        };
        assert_eq!(background.started(), vec![(farm.clone(), one_round)]);
        assert_eq!(state.active().get(&farm), Some(&Activity::Looping));

        // The next gesture, any of them, stops it instead of firing its own
        // action, and starts nothing.
        let (result, sent) =
            press_looping(&template, &mut state, "farm", Gesture::Tap, &background);
        assert_eq!(result.unwrap(), nothing);
        assert_eq!(sent, vec![]);
        assert_eq!(background.stopped(), vec![farm.clone()]);
        assert_eq!(background.started().len(), 1);
        assert!(state.active().is_empty(), "{:?}", state.active());

        // Stopped, the tap fires its own action again.
        let (_, sent) = press_looping(&template, &mut state, "farm", Gesture::Tap, &background);
        assert_eq!(sent, vec![emit(tap_of(M))]);

        // A body of steps: each batch at its time, the wait in place of the gap.
        press_looping(&template, &mut state, "spin", Gesture::Tap, &background)
            .0
            .unwrap();
        let (id, job) = background.started().pop().unwrap();
        assert_eq!(id, ComponentId::new("spin"));
        assert_eq!(
            job,
            LoopJob {
                plan: Plan {
                    ops: vec![
                        at(0, vec![down(SHIFT)]),
                        at(40, vec![down(W)]),
                        at(80, vec![up(W)]),
                        at(120, vec![up(SHIFT)]),
                        at(220, tap_of(A)),
                    ],
                    on_success: vec![],
                },
                every: Duration::from_millis(500),
            }
        );
        // A long press, which `spin` does not have, is refused and stops nothing.
        let (result, _) = press_looping(
            &template,
            &mut state,
            "spin",
            Gesture::LongPress,
            &background,
        );
        assert!(
            matches!(result, Err(AppError::Refused(Refusal::NoGesture))),
            "{result:?}"
        );
        assert_eq!(
            state.active().get(&ComponentId::new("spin")),
            Some(&Activity::Looping)
        );

        // A body that does not compile starts nothing.
        let (result, _) = press_looping(&template, &mut state, "cast", Gesture::Tap, &background);
        assert!(
            matches!(
                result,
                Err(AppError::Domain(DomainError::ActionNotBound(_)))
            ),
            "{result:?}"
        );
        assert_eq!(background.started().len(), 2);
        assert_eq!(state.active().get(&ComponentId::new("cast")), None);
    }

    #[test]
    fn release_all_stops_the_loops() {
        let template = with_loops();
        let mut state = RuntimeState::new(SidebarSide::Right, page_id(0));
        let background = RecordingBackground::new();
        for (id, gesture) in [("spin", Gesture::Tap), ("farm", Gesture::DoubleTap)] {
            press_looping(&template, &mut state, id, gesture, &background)
                .0
                .unwrap();
        }
        assert_eq!(state.active().len(), 2);

        // Every loop is told to stop, in the order of their ids, with no key sent.
        let timeline = Timeline::new();
        release_all(&mut state, &timeline, &timeline, &background).unwrap();
        assert_eq!(timeline.entries(), vec![]);
        assert_eq!(
            background.stopped(),
            vec![ComponentId::new("farm"), ComponentId::new("spin")]
        );
        assert!(state.active().is_empty());

        // The lock does it too: a loop goes through the lock, as keys do,
        // and the lock going on stops it.
        press_looping(&template, &mut state, "spin", Gesture::Tap, &background)
            .0
            .unwrap();
        let (result, sent) =
            press_looping(&template, &mut state, "lock", Gesture::Tap, &background);
        assert!(result.is_ok(), "{result:?}");
        assert_eq!(sent, vec![]);
        assert!(state.is_locked());
        assert_eq!(background.stopped().len(), 3);
        assert!(state.active().is_empty());
        press_looping(&template, &mut state, "spin", Gesture::Tap, &background)
            .0
            .unwrap();
        assert_eq!(background.started().len(), 4);
        assert_eq!(
            state.active().get(&ComponentId::new("spin")),
            Some(&Activity::Looping)
        );
    }

    // --- A repeat ---

    /// A repeat of `code` every `every_ms`.
    fn repeating(code: u16, every_ms: u64) -> Action {
        Action::Repeat(plinth_domain::action::RepeatAction {
            keys: KeyMacro::new(vec![KeyChord::single(ScanCode(code))]).unwrap(),
            every: Duration::from_millis(every_ms),
        })
    }

    /// `zoom`, a repeat of Q every 50 ms, and `pan`, one of A every 200 ms;
    /// `farm`, a loop of Q on its tap; `run`, a hold of W on its tap; and
    /// `plain`, M on its tap; with the lock in the sidebar.
    fn with_repeats() -> Template {
        TemplateFixture::new()
            .page(vec![
                ComponentBuilder::button("zoom")
                    .tap(repeating(Q, 50))
                    .build(),
                ComponentBuilder::button("pan")
                    .at(0, 1)
                    .tap(repeating(A, 200))
                    .build(),
                ComponentBuilder::button("farm")
                    .at(0, 2)
                    .tap(looping(vec![tap_step(&[], Q)], 1000))
                    .build(),
                ComponentBuilder::button("run")
                    .at(0, 3)
                    .tap(hold(&[], W))
                    .build(),
                ComponentBuilder::button("plain")
                    .at(0, 4)
                    .tap(keys(M))
                    .build(),
            ])
            .sidebar(vec![ComponentBuilder::button("lock")
                .tap(Action::App(AppAction::ToggleLock))
                .build()])
            .build()
    }

    #[test]
    fn down_starts_a_repeat_and_release_stops_it() {
        let template = with_repeats();
        let mut state = RuntimeState::new(SidebarSide::Right, page_id(0));
        let background = RecordingBackground::new();
        let nothing = Outcome {
            transition: NavTransition::None,
            quit: false,
            toggle_mouse_guard: false,
            launch: None,
        };
        let zoom = ComponentId::new("zoom");

        // The pointer going down hands its keys to the background, every
        // 50 ms, sends nothing itself, and takes note of the repeat.
        let (result, sent) =
            press_looping(&template, &mut state, "zoom", Gesture::Down, &background);
        assert_eq!(result.unwrap(), nothing);
        assert_eq!(sent, vec![]);
        let job = LoopJob {
            plan: Plan {
                ops: vec![at(0, tap_of(Q))],
                on_success: vec![],
            },
            every: Duration::from_millis(50),
        };
        assert_eq!(background.started(), vec![(zoom.clone(), job.clone())]);
        assert_eq!(state.active().get(&zoom), Some(&Activity::Repeating));

        // Down again, as after a lift that never came, starts it over: it
        // does not stop it.
        press_looping(&template, &mut state, "zoom", Gesture::Down, &background)
            .0
            .unwrap();
        assert_eq!(background.started().len(), 2);
        assert_eq!(background.stopped(), vec![]);
        assert_eq!(state.active().get(&zoom), Some(&Activity::Repeating));

        // The release stops it and forgets it, once.
        assert!(release_repeat(&zoom, &mut state, &background));
        assert_eq!(background.stopped(), vec![zoom.clone()]);
        assert!(state.active().is_empty(), "{:?}", state.active());
        assert!(!release_repeat(&zoom, &mut state, &background));
        assert_eq!(background.stopped(), vec![zoom.clone()]);

        // A release never stops a loop or a hold: only a gesture does.
        press_looping(&template, &mut state, "farm", Gesture::Tap, &background)
            .0
            .unwrap();
        press_looping(&template, &mut state, "run", Gesture::Tap, &background)
            .0
            .unwrap();
        for id in ["farm", "run"] {
            assert!(!release_repeat(
                &ComponentId::new(id),
                &mut state,
                &background
            ));
        }
        assert_eq!(background.stopped(), vec![zoom.clone()]);
        assert_eq!(state.active().len(), 2);

        // Only a repeat has the pointer going down.
        let (result, sent) =
            press_looping(&template, &mut state, "plain", Gesture::Down, &background);
        assert!(
            matches!(result, Err(AppError::Refused(Refusal::NoGesture))),
            "{result:?}"
        );
        assert_eq!(sent, vec![]);

        // A repeat whose send failed is forgotten, as a loop is.
        press_looping(&template, &mut state, "zoom", Gesture::Down, &background)
            .0
            .unwrap();
        assert!(loop_failed(&mut state, &zoom));
        assert_eq!(state.active().get(&zoom), None);
    }

    #[test]
    fn touch_ended_stops_every_repeat() {
        let template = with_repeats();
        let mut state = RuntimeState::new(SidebarSide::Right, page_id(0));
        let background = RecordingBackground::new();
        for (id, gesture) in [
            ("pan", Gesture::Down),
            ("zoom", Gesture::Down),
            ("farm", Gesture::Tap),
            ("run", Gesture::Tap),
        ] {
            press_looping(&template, &mut state, id, gesture, &background)
                .0
                .unwrap();
        }
        assert_eq!(state.active().len(), 4);

        // Every repeat stops, in the order of their ids; the loop and the
        // hold go on.
        assert!(stop_repeats(&mut state, &background));
        assert_eq!(
            background.stopped(),
            vec![ComponentId::new("pan"), ComponentId::new("zoom")]
        );
        assert_eq!(
            state.active().keys().cloned().collect::<Vec<_>>(),
            vec![ComponentId::new("farm"), ComponentId::new("run")]
        );
        // With none left, nothing changes.
        assert!(!stop_repeats(&mut state, &background));
        assert_eq!(background.stopped().len(), 2);
    }

    #[test]
    fn a_tap_on_a_repeat_sends_once() {
        let template = with_repeats();
        let mut state = RuntimeState::new(SidebarSide::Right, page_id(0));
        let background = RecordingBackground::new();
        // Enter or Space: its keys once, and nothing starts.
        let (result, sent) =
            press_looping(&template, &mut state, "zoom", Gesture::Tap, &background);
        assert!(result.is_ok(), "{result:?}");
        assert_eq!(sent, vec![emit(tap_of(Q))]);
        assert_eq!(background.started(), vec![]);
        assert!(state.active().is_empty(), "{:?}", state.active());
    }

    /// 2026-12-10 at `hour`:`minute`:`second`.
    fn local(hour: u8, minute: u8, second: u8) -> plinth_domain::LocalTime {
        plinth_domain::LocalTime {
            year: 2026,
            month: 12,
            day: 10,
            hour,
            minute,
            second,
        }
    }

    /// The clock in the format `format`.
    fn clock_in(format: &str) -> plinth_domain::Show {
        plinth_domain::Show {
            source: Source::Clock(plinth_domain::ClockFormat::parse(format).unwrap()),
            every_ms: None,
            faces: Vec::new(),
            decimal_mark: '.',
        }
    }

    /// A page with two clocks, `clock` in `HH:mm` and `date` in
    /// `dd/MM/yyyy`, neither with a tap, and `b`, which sends M.
    fn with_clocks() -> Template {
        TemplateFixture::new()
            .page(vec![
                ComponentBuilder::button("clock")
                    .no_tap()
                    .label("{value}")
                    .show(clock_in("HH:mm"))
                    .build(),
                ComponentBuilder::button("date")
                    .at(0, 1)
                    .no_tap()
                    .label("{value}")
                    .show(clock_in("dd/MM/yyyy"))
                    .build(),
                ComponentBuilder::button("b").at(0, 2).tap(keys(M)).build(),
            ])
            .build()
    }

    fn ids(raw: &[&str]) -> Vec<ComponentId> {
        raw.iter().map(|id| ComponentId::new(*id)).collect()
    }

    #[test]
    fn read_sources_keeps_each_reading() {
        use crate::testing::FakeReadings;
        let template = with_clocks();
        let mut state = RuntimeState::new(SidebarSide::Right, page_id(0));
        let readings = FakeReadings::at(local(13, 5, 0));

        assert!(read_sources(
            &ids(&["clock"]),
            &template,
            &mut state,
            &readings
        ));

        assert_eq!(
            state.reading(&ComponentId::new("clock")),
            Some(&Reading::Time(local(13, 5, 0)))
        );
        // Only what is due is read.
        assert_eq!(state.reading(&ComponentId::new("date")), None);
        // A button that shows nothing, or one the template lacks, is skipped.
        assert!(!read_sources(
            &ids(&["b", "gone"]),
            &template,
            &mut state,
            &readings
        ));
        assert_eq!(state.readings().len(), 1);
    }

    #[test]
    fn read_sources_tells_only_a_change_of_what_shows() {
        use crate::testing::FakeReadings;
        let template = with_clocks();
        let mut state = RuntimeState::new(SidebarSide::Right, page_id(0));
        let readings = FakeReadings::at(local(13, 5, 0));
        read_sources(&ids(&["clock"]), &template, &mut state, &readings);

        // 13:05:30 still shows 13:05: kept, but nothing to tell.
        readings.set_time(Some(local(13, 5, 30)));
        assert!(!read_sources(
            &ids(&["clock"]),
            &template,
            &mut state,
            &readings
        ));
        assert_eq!(
            state.reading(&ComponentId::new("clock")),
            Some(&Reading::Time(local(13, 5, 30)))
        );
        // 13:06 does.
        readings.set_time(Some(local(13, 6, 0)));
        assert!(read_sources(
            &ids(&["clock"]),
            &template,
            &mut state,
            &readings
        ));
    }

    #[test]
    fn a_failed_reading_is_unavailable() {
        use crate::testing::FakeReadings;
        let template = with_clocks();
        let mut state = RuntimeState::new(SidebarSide::Right, page_id(0));
        let readings = FakeReadings::at(local(13, 5, 0));
        read_sources(&ids(&["clock"]), &template, &mut state, &readings);

        readings.set_time(None);
        assert!(read_sources(
            &ids(&["clock"]),
            &template,
            &mut state,
            &readings
        ));
        assert_eq!(
            state.reading(&ComponentId::new("clock")),
            Some(&Reading::Unavailable)
        );
        // Not read and unavailable show the same dash: nothing to tell.
        let mut fresh = RuntimeState::new(SidebarSide::Right, page_id(0));
        assert!(!read_sources(
            &ids(&["clock"]),
            &template,
            &mut fresh,
            &readings
        ));
        assert_eq!(
            fresh.reading(&ComponentId::new("clock")),
            Some(&Reading::Unavailable)
        );
    }

    #[test]
    fn each_reading_is_asked_once_per_round() {
        use crate::testing::FakeReadings;
        let template = with_clocks();
        let mut state = RuntimeState::new(SidebarSide::Right, page_id(0));
        let readings = FakeReadings::at(local(13, 5, 0));

        read_sources(&ids(&["clock", "date"]), &template, &mut state, &readings);

        assert_eq!(readings.local_time_calls(), 1);
        assert_eq!(
            state.reading(&ComponentId::new("date")),
            Some(&Reading::Time(local(13, 5, 0)))
        );
        // Nothing due, nothing asked.
        read_sources(&[], &template, &mut state, &readings);
        assert_eq!(readings.local_time_calls(), 1);
    }

    const GIB: u64 = 1024 * 1024 * 1024;

    /// A button `id` at row 0, column `col`, with no tap, that shows
    /// `source` in a label `label`.
    fn showing(id: &str, col: u16, label: &str, source: Source) -> plinth_domain::Component {
        ComponentBuilder::button(id)
            .at(0, col)
            .no_tap()
            .label(label)
            .show(plinth_domain::Show {
                source,
                every_ms: None,
                faces: Vec::new(),
                decimal_mark: '.',
            })
            .build()
    }

    /// A page with two CPU loads, `cpu` and `cpu_too`, and the memory in
    /// percent, `memory`, and in GB, `memory_gb`.
    fn with_system() -> Template {
        use plinth_domain::MemoryUnit;
        TemplateFixture::new()
            .page(vec![
                showing("cpu", 0, "CPU {value}%", Source::SystemCpu),
                showing("cpu_too", 1, "{value}", Source::SystemCpu),
                showing(
                    "memory",
                    2,
                    "RAM {value}%",
                    Source::SystemMemory(MemoryUnit::Percent),
                ),
                showing(
                    "memory_gb",
                    3,
                    "{value} GB",
                    Source::SystemMemory(MemoryUnit::Gb),
                ),
            ])
            .build()
    }

    /// 24 GiB in use of 32 GiB.
    fn three_quarters() -> plinth_domain::MemoryUse {
        plinth_domain::MemoryUse {
            total_bytes: 32 * GIB,
            available_bytes: 8 * GIB,
        }
    }

    #[test]
    fn two_cpu_buttons_ask_the_cpu_load_once() {
        use crate::testing::FakeReadings;
        let template = with_system();
        let mut state = RuntimeState::new(SidebarSide::Right, page_id(0));
        let readings = FakeReadings::new();
        readings.set_cpu_load(Ok(Some(17)));

        assert!(read_sources(
            &ids(&["cpu", "cpu_too"]),
            &template,
            &mut state,
            &readings
        ));

        assert_eq!(readings.cpu_load_calls(), 1);
        assert_eq!(readings.memory_calls(), 0);
        assert_eq!(readings.local_time_calls(), 0);
        for id in ["cpu", "cpu_too"] {
            assert_eq!(
                state.reading(&ComponentId::new(id)),
                Some(&Reading::Percent(17)),
                "{id}"
            );
        }
    }

    #[test]
    fn the_memory_in_percent_and_in_gb_asks_the_memory_once() {
        use crate::testing::FakeReadings;
        let template = with_system();
        let mut state = RuntimeState::new(SidebarSide::Right, page_id(0));
        let readings = FakeReadings::new();
        readings.set_memory(Some(three_quarters()));

        assert!(read_sources(
            &ids(&["memory", "memory_gb"]),
            &template,
            &mut state,
            &readings
        ));

        assert_eq!(readings.memory_calls(), 1);
        assert_eq!(readings.cpu_load_calls(), 0);
        assert_eq!(
            state.reading(&ComponentId::new("memory")),
            Some(&Reading::Percent(75))
        );
        assert_eq!(
            state.reading(&ComponentId::new("memory_gb")),
            Some(&Reading::Gigabytes { tenths: 240 })
        );
        // A round with nothing of the memory due does not ask it.
        read_sources(&ids(&["cpu"]), &template, &mut state, &readings);
        assert_eq!(readings.memory_calls(), 1);
        assert_eq!(readings.cpu_load_calls(), 1);
    }

    #[test]
    fn a_cpu_load_not_measured_yet_shows_a_dash() {
        use crate::testing::FakeReadings;
        let template = with_system();
        let mut state = RuntimeState::new(SidebarSide::Right, page_id(0));
        let readings = FakeReadings::new();
        let label = |state: &RuntimeState, id: &str| {
            query_render_state(&template, state, 1, false)
                .view
                .page
                .components
                .into_iter()
                .find(|c| c.id == id)
                .unwrap()
                .label
        };

        readings.set_cpu_load(Ok(Some(17)));
        readings.set_memory(Some(three_quarters()));
        read_sources(
            &ids(&["cpu", "memory", "memory_gb"]),
            &template,
            &mut state,
            &readings,
        );
        assert_eq!(label(&state, "cpu").as_deref(), Some("CPU 17%"));
        assert_eq!(label(&state, "memory").as_deref(), Some("RAM 75%"));
        assert_eq!(label(&state, "memory_gb").as_deref(), Some("24.0 GB"));

        // No time measured since the last reading: a dash, and the view
        // changes.
        readings.set_cpu_load(Ok(None));
        assert!(read_sources(
            &ids(&["cpu"]),
            &template,
            &mut state,
            &readings
        ));
        assert_eq!(
            state.reading(&ComponentId::new("cpu")),
            Some(&Reading::Unavailable)
        );
        assert_eq!(label(&state, "cpu").as_deref(), Some("CPU \u{2013}%"));

        // A failure is a dash too, for the CPU and for the memory.
        readings.set_cpu_load(Err(crate::ports::ReadError("no".into())));
        readings.set_memory(None);
        read_sources(
            &ids(&["cpu", "memory", "memory_gb"]),
            &template,
            &mut state,
            &readings,
        );
        assert_eq!(label(&state, "cpu").as_deref(), Some("CPU \u{2013}%"));
        assert_eq!(label(&state, "memory").as_deref(), Some("RAM \u{2013}%"));
        assert_eq!(label(&state, "memory_gb").as_deref(), Some("\u{2013} GB"));

        // A load over 100, which the port never gives, shows as 100.
        readings.set_cpu_load(Ok(Some(150)));
        read_sources(&ids(&["cpu"]), &template, &mut state, &readings);
        assert_eq!(label(&state, "cpu").as_deref(), Some("CPU 100%"));
    }

    #[test]
    fn a_button_without_a_tap_is_not_pressed() {
        let template = with_clocks();
        let mut state = RuntimeState::new(SidebarSide::Right, page_id(0));
        let before = state.clone();

        for gesture in [
            Gesture::Tap,
            Gesture::LongPress,
            Gesture::DoubleTap,
            Gesture::Down,
        ] {
            let (result, sent) = press_with(&template, &mut state, "clock", gesture);
            assert!(
                matches!(result, Err(AppError::Refused(Refusal::NoGesture))),
                "{gesture}: {result:?}"
            );
            assert_eq!(sent, vec![], "{gesture}");
        }
        assert_eq!(state, before);
    }

    #[test]
    fn the_view_shows_the_value_of_a_button_without_a_tap() {
        use crate::testing::FakeReadings;
        let template = with_clocks();
        let mut state = RuntimeState::new(SidebarSide::Right, page_id(0));
        let button = |state: &RuntimeState, id: &str| {
            query_render_state(&template, state, 1, false)
                .view
                .page
                .components
                .into_iter()
                .find(|c| c.id == id)
                .unwrap()
        };

        let clock = button(&state, "clock");
        assert_eq!(clock.action_kind, ActionKind::None);
        assert!(!clock.enabled);
        assert_eq!(clock.label.as_deref(), Some("\u{2013}"));
        assert_eq!(button(&state, "b").action_kind, ActionKind::Keys);

        let readings = FakeReadings::at(local(13, 5, 9));
        read_sources(&ids(&["clock", "date"]), &template, &mut state, &readings);
        assert_eq!(button(&state, "clock").label.as_deref(), Some("13:05"));
        assert_eq!(button(&state, "date").label.as_deref(), Some("10/12/2026"));
    }

    #[test]
    fn the_view_carries_the_sublabel_with_its_value() {
        let es = plinth_domain::LanguageTag::parse("es").unwrap();
        let mut cpu = ComponentBuilder::button("cpu")
            .no_tap()
            .label("CPU")
            .show(cpu_with(vec![plinth_domain::show::Face {
                sublabel: Some("Hot {value}%".into()),
                ..face_above(80)
            }]))
            .build();
        cpu.visual.sublabel = Some("{value}%".into());
        cpu.languages.insert(
            es.clone(),
            plinth_domain::LanguageEntry {
                sublabel: Some("{value} %".into()),
                ..Default::default()
            },
        );
        let template = TemplateFixture::new().page(vec![cpu]).build();
        let mut state = RuntimeState::new(SidebarSide::Right, page_id(0));
        let sublabel = |template: &Template, state: &RuntimeState| {
            query_render_state(template, state, 1, false)
                .view
                .page
                .components[0]
                .sublabel
                .clone()
        };

        // Not read yet: the en dash of no value.
        assert_eq!(sublabel(&template, &state).as_deref(), Some("\u{2013}%"));
        state.set_reading(ComponentId::new("cpu"), Reading::Percent(42));
        assert_eq!(sublabel(&template, &state).as_deref(), Some("42%"));
        // In Spanish, its translation, with the value too.
        let spanish = template.in_language(Some(&es), None);
        assert_eq!(sublabel(&spanish, &state).as_deref(), Some("42 %"));
        // A face's goes over the translation.
        state.set_reading(ComponentId::new("cpu"), Reading::Percent(90));
        assert_eq!(sublabel(&spanish, &state).as_deref(), Some("Hot 90%"));
    }

    /// A face above `above` that changes nothing else.
    fn face_above(above: u32) -> plinth_domain::show::Face {
        plinth_domain::show::Face {
            condition: plinth_domain::show::Condition::Above(above),
            label: None,
            sublabel: None,
            icon: None,
            image: None,
            style: plinth_domain::ThemeOverrides::default(),
            tone: None,
            tap: None,
            languages: std::collections::BTreeMap::new(),
        }
    }

    /// The CPU, with `faces`.
    fn cpu_with(faces: Vec<plinth_domain::show::Face>) -> plinth_domain::Show {
        plinth_domain::Show {
            source: Source::SystemCpu,
            every_ms: None,
            faces,
            decimal_mark: '.',
        }
    }

    /// Ctrl+Shift+Esc, as the keys of a tap.
    fn task_manager() -> Action {
        Action::Keys(
            KeyMacro::new(vec![KeyChord::new(
                vec![ScanCode(29), ScanCode(42)],
                ScanCode(1),
            )
            .unwrap()])
            .unwrap(),
        )
    }

    const B: u16 = 48;

    /// `cpu`: a tap of A, B in `es`, and a face above 80 that sends
    /// Ctrl+Shift+Esc; `hot` always sends Ctrl+Shift+Esc.
    fn with_a_hot_face() -> Template {
        TemplateFixture::new()
            .page(vec![
                ComponentBuilder::button("cpu")
                    .tap(keys(A))
                    .language("es", Some(keys(B)), None)
                    .show(cpu_with(vec![plinth_domain::show::Face {
                        tap: Some(task_manager()),
                        ..face_above(80)
                    }]))
                    .build(),
                ComponentBuilder::button("hot")
                    .at(0, 1)
                    .tap(task_manager())
                    .build(),
            ])
            .build()
    }

    #[test]
    fn a_tap_fires_the_keys_of_its_face() {
        let template = with_a_hot_face();
        let mut state = RuntimeState::new(SidebarSide::Right, page_id(0));
        let (_, hot) = press_with(&template, &mut state, "hot", Gesture::Tap);
        assert!(!hot.is_empty());
        let cpu = ComponentId::new("cpu");

        // Not read yet, the button's own.
        let (result, sent) = press_with(&template, &mut state, "cpu", Gesture::Tap);
        assert!(result.is_ok(), "{result:?}");
        assert_eq!(sent, tap_of(A));
        state.set_reading(cpu.clone(), Reading::Percent(90));
        let (result, sent) = press_with(&template, &mut state, "cpu", Gesture::Tap);
        assert!(result.is_ok(), "{result:?}");
        assert_eq!(sent, hot);
        state.set_reading(cpu.clone(), Reading::Percent(10));
        assert_eq!(
            press_with(&template, &mut state, "cpu", Gesture::Tap).1,
            tap_of(A)
        );

        // In Spanish, the face goes over the language.
        let spanish = template.in_language(
            None,
            Some(&plinth_domain::LanguageTag::parse("es").unwrap()),
        );
        assert_eq!(
            press_with(&spanish, &mut state, "cpu", Gesture::Tap).1,
            tap_of(B)
        );
        state.set_reading(cpu, Reading::Percent(90));
        assert_eq!(press_with(&spanish, &mut state, "cpu", Gesture::Tap).1, hot);
    }

    /// A style with the background `#7a1f1f`.
    fn red_background() -> plinth_domain::ThemeOverrides {
        use plinth_domain::{Srgb8, ThemeCatalog, TokenPath, TokenRule, TokenSpec, TokenValue};
        let background = "color.button.background.rest";
        let red = TokenValue::Color(
            Srgb8 {
                r: 0x7a,
                g: 0x1f,
                b: 0x1f,
            }
            .into(),
        );
        ThemeCatalog::new(vec![TokenSpec {
            path: TokenPath::new(background).unwrap(),
            default: red.clone(),
            themeable: true,
            fixed: false,
            rule: TokenRule::Any,
            alias: None,
        }])
        .unwrap()
        .resolve_partial(vec![(background.to_string(), red)])
        .unwrap()
    }

    #[test]
    fn read_sources_tells_a_change_of_face() {
        use crate::testing::FakeReadings;
        // A label without `{value}`, and a face that only turns it red.
        let template = TemplateFixture::new()
            .page(vec![ComponentBuilder::button("cpu")
                .no_tap()
                .label("CPU")
                .show(cpu_with(vec![plinth_domain::show::Face {
                    style: red_background(),
                    ..face_above(80)
                }]))
                .build()])
            .build();
        let mut state = RuntimeState::new(SidebarSide::Right, page_id(0));
        let readings = FakeReadings::new();
        let mut read_at = |load: u8| {
            readings.set_cpu_load(Ok(Some(load)));
            read_sources(&ids(&["cpu"]), &template, &mut state, &readings)
        };

        // What it shows does not change with the load, only with the face.
        assert!(!read_at(10));
        assert!(!read_at(20));
        assert!(read_at(90));
        assert!(!read_at(95));
        assert!(read_at(30));
    }

    // --- Tones ---

    /// A catalog with four colours of a button's style, the colour of its
    /// sublabel, and the tones `danger` and `success` of the `default`
    /// theme.
    fn toned_catalog() -> plinth_domain::ThemeCatalog {
        use plinth_domain::{Srgb8, ThemeCatalog, TokenPath, TokenRule, TokenSpec, TokenValue};
        let spec = |path: &str, (r, g, b): (u8, u8, u8), themeable: bool| TokenSpec {
            path: TokenPath::new(path).unwrap(),
            default: TokenValue::Color(Srgb8 { r, g, b }.into()),
            themeable,
            fixed: false,
            rule: TokenRule::Any,
            alias: None,
        };
        ThemeCatalog::new(vec![
            spec("color.button.background.rest", (0x26, 0x2a, 0x3b), true),
            spec("color.button.text.rest", (0xe6, 0xe8, 0xf0), true),
            spec("color.button.secondary.text.rest", (0xa9, 0xb0, 0xc3), true),
            spec("color.button.border", (0x62, 0x6a, 0x90), true),
            spec("color.button.background.pressed", (0x34, 0x3a, 0x55), true),
            spec(
                "color.tone.danger.background.rest",
                (0x49, 0x1d, 0x20),
                false,
            ),
            spec(
                "color.tone.danger.background.pressed",
                (0x63, 0x27, 0x2c),
                false,
            ),
            spec("color.tone.danger.text", (0xf7, 0xe3, 0xe5), false),
            spec("color.tone.danger.border", (0xe2, 0x36, 0x45), false),
            spec(
                "color.tone.success.background.rest",
                (0x1d, 0x49, 0x2c),
                false,
            ),
            spec(
                "color.tone.success.background.pressed",
                (0x27, 0x63, 0x3b),
                false,
            ),
            spec("color.tone.success.text", (0xe3, 0xf7, 0xea), false),
            spec("color.tone.success.border", (0x36, 0xe2, 0x70), false),
        ])
        .unwrap()
    }

    /// The style each button of `template`'s first page is drawn with, as
    /// `name: value` pairs in the order the view gives them.
    fn styles(template: &Template, state: &RuntimeState) -> Vec<(String, Vec<String>)> {
        query_render_state(template, state, 1, false)
            .view
            .page
            .components
            .into_iter()
            .map(|c| {
                let vars = c
                    .style
                    .into_iter()
                    .map(|var| format!("{}: {}", var.name, var.value))
                    .collect();
                (c.id, vars)
            })
            .collect()
    }

    fn keys_m() -> Action {
        Action::Keys(KeyMacro::new(vec![KeyChord::single(ScanCode(M))]).unwrap())
    }

    #[test]
    fn the_render_state_carries_the_panel_background_id() {
        let image = |path: &str| plinth_domain::ImageAsset {
            origin: plinth_domain::ImageOrigin::File(
                plinth_domain::ImagePath::parse(path).unwrap(),
            ),
            kind: plinth_domain::ImageKind::Png,
            width: 1,
            height: 1,
            animated: false,
            bytes: vec![1u8, 2, 3].into(),
        };
        let builder = TemplateFixture::new()
            .page(vec![ComponentBuilder::button("a").tap(keys_m()).build()])
            .builder()
            .images(vec![image("a.png"), image("b.png")]);
        let panel_background = |template: &Template| {
            let state = RuntimeState::new(SidebarSide::Right, template.home().clone());
            query_render_state(template, &state, 3, false).panel_background_id
        };

        let with = builder
            .clone()
            .panel_background(Some(ImageRef(1)))
            .build()
            .unwrap();
        assert_eq!(panel_background(&with), Some(image_id(3, ImageRef(1))));
        let without = builder.build().unwrap();
        assert_eq!(panel_background(&without), None);
    }

    #[test]
    fn button_style_wins_over_tone_and_tone_over_theme() {
        let catalog = toned_catalog();
        let mut toned = ComponentBuilder::button("toned").tap(keys_m()).build();
        toned.tone = Some(plinth_domain::theme::Tone::Danger);
        toned.style = catalog
            .resolve_partial(vec![(
                "color.button.text.rest".into(),
                plinth_domain::TokenValue::Color(
                    plinth_domain::Srgb8 {
                        r: 0xff,
                        g: 0xff,
                        b: 0xff,
                    }
                    .into(),
                ),
            )])
            .unwrap();
        let plain = ComponentBuilder::button("plain")
            .at(0, 1)
            .tap(keys_m())
            .build();
        let template = TemplateFixture::new()
            .page(vec![toned, plain])
            .builder()
            .theme(catalog.defaults())
            .build()
            .unwrap();
        let state = RuntimeState::new(SidebarSide::Right, page_id(0));
        assert_eq!(
            styles(&template, &state),
            vec![
                (
                    "toned".to_string(),
                    vec![
                        "--plinth-color-button-background-rest: #491d20".to_string(),
                        "--plinth-color-button-text-rest: #ffffff".to_string(),
                        // The sublabel follows the style's text, over the tone's.
                        "--plinth-color-button-secondary-text-rest: #ffffff".to_string(),
                        // This theme gives the tone no icon: it follows the tone's text.
                        "--plinth-color-button-icon-rest: #f7e3e5".to_string(),
                        "--plinth-color-button-border: #e23645".to_string(),
                        "--plinth-color-button-background-pressed: #63272c".to_string(),
                    ]
                ),
                // Without a tone, the button keeps the theme.
                ("plain".to_string(), vec![]),
            ]
        );
    }

    /// `quit` in the sidebar and `bye` on the page, both of `tone`, drawn with the theme of
    /// [`toned_catalog`] and Quit's colours: the colours each is sent with, by their name.
    fn quits_sent(tone: Option<plinth_domain::theme::Tone>) -> [BTreeMap<String, String>; 2] {
        use plinth_domain::{Srgb8, ThemeCatalog, TokenPath, TokenRule, TokenSpec, TokenValue};
        let quits = |path: &str, (r, g, b): (u8, u8, u8)| TokenSpec {
            path: TokenPath::new(path).unwrap(),
            default: TokenValue::Color(Srgb8 { r, g, b }.into()),
            themeable: false,
            fixed: true,
            rule: TokenRule::Any,
            alias: None,
        };
        let mut specs = toned_catalog().specs().to_vec();
        specs.extend([
            quits("color.quit.background", (0xb2, 0x3a, 0x48)),
            quits("color.quit.pressed", (0xc6, 0x4a, 0x58)),
            quits("color.quit.text", (0xff, 0xff, 0xff)),
        ]);
        let button = |id: &str| {
            let mut button = ComponentBuilder::button(id)
                .tap(Action::App(AppAction::Quit))
                .build();
            button.tone = tone;
            button
        };
        let template = TemplateFixture::new()
            .page(vec![button("bye")])
            .sidebar(vec![button("quit")])
            .builder()
            .theme(ThemeCatalog::new(specs).unwrap().defaults())
            .build()
            .unwrap();
        let state = RuntimeState::new(SidebarSide::Right, page_id(0));
        let sent = query_render_state(&template, &state, 1, false);
        [&sent.sidebar[0], &sent.view.page.components[0]].map(|button| {
            let vars = button.style.iter();
            vars.map(|var| (var.name.clone(), var.value.clone()))
                .collect()
        })
    }

    #[test]
    fn plain_quit_is_sent_red() {
        let wanted = [
            ("--plinth-color-button-background-pressed", "#c64a58"),
            ("--plinth-color-button-background-rest", "#b23a48"),
            ("--plinth-color-button-chip-background-rest", "#00000000"),
            ("--plinth-color-button-halo-rest", "#00000000"),
            ("--plinth-color-button-icon-rest", "#ffffff"),
            ("--plinth-color-button-secondary-text-rest", "#ffffff"),
            ("--plinth-color-button-shadow", "#00000000"),
            ("--plinth-color-button-text-rest", "#ffffff"),
        ];
        let wanted: BTreeMap<String, String> = wanted
            .map(|(name, value)| (name.to_string(), value.to_string()))
            .into();
        assert_eq!(quits_sent(None), [wanted.clone(), wanted]);
    }

    #[test]
    fn a_toned_quit_is_sent_in_its_tone() {
        for sent in quits_sent(Some(plinth_domain::theme::Tone::Danger)) {
            let of = |name: &str| sent.get(&format!("--plinth-color-button-{name}"));
            let is = |name: &str, value: &str| {
                assert_eq!(of(name).map(String::as_str), Some(value), "{name}")
            };
            is("background-rest", "#491d20");
            is("background-pressed", "#63272c");
            is("text-rest", "#f7e3e5");
            is("icon-rest", "#f7e3e5");
            is("border", "#e23645");
            // A tone gives no shadow: Quit still has none.
            is("shadow", "#00000000");
        }
    }

    #[test]
    fn a_face_tone_replaces_the_button_tone() {
        use crate::testing::FakeReadings;
        let mut cpu = ComponentBuilder::button("cpu")
            .tap(keys_m())
            .label("CPU")
            .show(cpu_with(vec![plinth_domain::show::Face {
                tone: Some(plinth_domain::theme::Tone::Success),
                ..face_above(80)
            }]))
            .build();
        cpu.tone = Some(plinth_domain::theme::Tone::Danger);
        let template = TemplateFixture::new()
            .page(vec![cpu])
            .builder()
            .theme(toned_catalog().defaults())
            .build()
            .unwrap();
        let mut state = RuntimeState::new(SidebarSide::Right, page_id(0));
        let readings = FakeReadings::new();
        let background = |state: &RuntimeState| styles(&template, state)[0].1.first().cloned();

        readings.set_cpu_load(Ok(Some(90)));
        read_sources(&ids(&["cpu"]), &template, &mut state, &readings);
        assert_eq!(
            background(&state).as_deref(),
            Some("--plinth-color-button-background-rest: #1d492c")
        );
        readings.set_cpu_load(Ok(Some(20)));
        read_sources(&ids(&["cpu"]), &template, &mut state, &readings);
        assert_eq!(
            background(&state).as_deref(),
            Some("--plinth-color-button-background-rest: #491d20")
        );
    }

    // --- A button of two states ---

    /// F11, the key of `full_screen`.
    const F11: u16 = 87;
    /// Esc.
    const ESC: u16 = 1;

    /// A face for the state `on` that changes nothing else.
    fn face_on(on: bool) -> plinth_domain::show::Face {
        plinth_domain::show::Face {
            condition: plinth_domain::show::Condition::Value(on),
            ..face_above(0)
        }
    }

    /// `self.toggle`, with `faces`.
    fn toggle_with(faces: Vec<plinth_domain::show::Face>) -> plinth_domain::Show {
        plinth_domain::Show {
            source: Source::SelfToggle,
            every_ms: None,
            faces,
            decimal_mark: '.',
        }
    }

    /// `full_screen`, as `desktop` has it: F11, "Full screen", and "Exit
    /// full screen" while it is on.
    fn full_screen() -> ComponentBuilder {
        ComponentBuilder::button("full_screen")
            .tap(keys(F11))
            .label("Full screen")
            .show(toggle_with(vec![plinth_domain::show::Face {
                label: Some("Exit full screen".into()),
                ..face_on(true)
            }]))
    }

    /// The label `id` shows on the page on screen.
    fn label_of(template: &Template, state: &RuntimeState, id: &str) -> Option<String> {
        query_render_state(template, state, 1, false)
            .view
            .page
            .components
            .into_iter()
            .find(|c| c.id == id)
            .unwrap()
            .label
    }

    #[test]
    fn a_tap_switches_full_screen_on_and_off() {
        let template = TemplateFixture::new()
            .page(vec![full_screen().build()])
            .build();
        let mut state = RuntimeState::new(SidebarSide::Right, page_id(0));
        let id = ComponentId::new("full_screen");
        assert_eq!(state.reading(&id), None);
        assert_eq!(
            label_of(&template, &state, "full_screen").as_deref(),
            Some("Full screen")
        );

        let (result, sent) = press_with(&template, &mut state, "full_screen", Gesture::Tap);
        assert!(result.is_ok(), "{result:?}");
        assert_eq!(sent, tap_of(F11));
        assert_eq!(state.reading(&id), Some(&Reading::Toggle(true)));
        assert_eq!(
            label_of(&template, &state, "full_screen").as_deref(),
            Some("Exit full screen")
        );

        let (result, sent) = press_with(&template, &mut state, "full_screen", Gesture::Tap);
        assert!(result.is_ok(), "{result:?}");
        assert_eq!(sent, tap_of(F11));
        assert_eq!(state.reading(&id), Some(&Reading::Toggle(false)));
        assert_eq!(
            label_of(&template, &state, "full_screen").as_deref(),
            Some("Full screen")
        );
    }

    #[test]
    fn a_tap_refused_or_not_sent_does_not_switch() {
        let template = TemplateFixture::new()
            .page(vec![full_screen().disabled_when_locked(true).build()])
            .build();
        let id = ComponentId::new("full_screen");

        // The lock refuses it.
        let mut state = RuntimeState::new(SidebarSide::Right, page_id(0));
        state.toggle_lock();
        let (result, sent) = press_with(&template, &mut state, "full_screen", Gesture::Tap);
        assert!(
            matches!(result, Err(AppError::Refused(Refusal::LockEngaged))),
            "{result:?}"
        );
        assert_eq!(sent, vec![]);
        assert_eq!(state.reading(&id), None);

        // Its keys do not go out.
        let mut state = RuntimeState::new(SidebarSide::Right, page_id(0));
        let input = FailingInputSender::failing_at(1);
        let seen = state.nav().current();
        let result = press(
            &id,
            Gesture::Tap,
            &seen,
            &template,
            &mut state,
            &input,
            &FakeKeybindProvider::new(vec![], ActionCatalog::from_actions([])),
            &FakeClock::new(),
            &NoBackground,
        );
        assert!(matches!(result, Err(AppError::Input(_))), "{result:?}");
        assert_eq!(state.reading(&id), None);
    }

    #[test]
    fn only_a_tap_switches_a_toggle() {
        let template = TemplateFixture::new()
            .page(vec![full_screen()
                .long_press(keys(Q))
                .double_tap(keys(M))
                .build()])
            .build();
        let mut state = RuntimeState::new(SidebarSide::Right, page_id(0));
        let id = ComponentId::new("full_screen");

        let (result, sent) = press_with(&template, &mut state, "full_screen", Gesture::LongPress);
        assert!(result.is_ok(), "{result:?}");
        assert_eq!(sent, tap_of(Q));
        let (result, sent) = press_with(&template, &mut state, "full_screen", Gesture::DoubleTap);
        assert!(result.is_ok(), "{result:?}");
        assert_eq!(sent, tap_of(M));
        assert_eq!(state.reading(&id), None);
    }

    #[test]
    fn the_tap_that_stops_a_hold_does_not_switch() {
        let hold_w = Action::Hold(KeyMacro::new(vec![KeyChord::single(ScanCode(W))]).unwrap());
        let template = TemplateFixture::new()
            .page(vec![full_screen().long_press(hold_w).build()])
            .build();
        let mut state = RuntimeState::new(SidebarSide::Right, page_id(0));
        let id = ComponentId::new("full_screen");

        let (result, sent) = press_with(&template, &mut state, "full_screen", Gesture::LongPress);
        assert!(result.is_ok(), "{result:?}");
        assert_eq!(sent, vec![KeyEvent::down(ScanCode(W))]);
        assert!(state.active().contains_key(&id));

        // The tap only lets W go.
        let (result, sent) = press_with(&template, &mut state, "full_screen", Gesture::Tap);
        assert!(result.is_ok(), "{result:?}");
        assert_eq!(sent, vec![KeyEvent::up(ScanCode(W))]);
        assert!(state.active().is_empty());
        assert_eq!(state.reading(&id), None);
        // The next one switches it.
        let (_, sent) = press_with(&template, &mut state, "full_screen", Gesture::Tap);
        assert_eq!(sent, tap_of(F11));
        assert_eq!(state.reading(&id), Some(&Reading::Toggle(true)));
    }

    #[test]
    fn a_face_of_a_state_gives_its_look_and_its_keys() {
        // On, the tap sends Esc; off, from the start, it says so.
        let template = TemplateFixture::new()
            .page(vec![ComponentBuilder::button("mode")
                .tap(keys(F11))
                .label("Mode")
                .show(toggle_with(vec![
                    plinth_domain::show::Face {
                        tap: Some(keys(ESC)),
                        label: Some("Leave".into()),
                        ..face_on(true)
                    },
                    plinth_domain::show::Face {
                        label: Some("Enter {value}".into()),
                        ..face_on(false)
                    },
                ]))
                .build()])
            .build();
        let mut state = RuntimeState::new(SidebarSide::Right, page_id(0));
        assert_eq!(
            label_of(&template, &state, "mode").as_deref(),
            Some("Enter off")
        );

        assert_eq!(
            press_with(&template, &mut state, "mode", Gesture::Tap).1,
            tap_of(F11)
        );
        assert_eq!(
            label_of(&template, &state, "mode").as_deref(),
            Some("Leave")
        );
        assert_eq!(
            press_with(&template, &mut state, "mode", Gesture::Tap).1,
            tap_of(ESC)
        );
        assert_eq!(
            label_of(&template, &state, "mode").as_deref(),
            Some("Enter off")
        );
    }

    #[test]
    fn read_sources_never_reads_a_toggle() {
        use crate::testing::FakeReadings;
        let template = TemplateFixture::new()
            .page(vec![full_screen().build()])
            .build();
        let mut state = RuntimeState::new(SidebarSide::Right, page_id(0));
        let id = ComponentId::new("full_screen");
        state.switch_toggle(&id);
        let readings = FakeReadings::new();

        assert!(!read_sources(
            &ids(&["full_screen"]),
            &template,
            &mut state,
            &readings
        ));
        assert_eq!(state.reading(&id), Some(&Reading::Toggle(true)));
        assert_eq!(
            (
                readings.local_time_calls(),
                readings.cpu_load_calls(),
                readings.memory_calls()
            ),
            (0, 0, 0)
        );
    }

    // --- The lock and the mouse guard, while they are on ---

    use plinth_domain::theme::Tone;

    /// The two buttons that turn something of the panel on and off, on the page and in the sidebar, each
    /// made by `make`.
    fn with_panel_toggles(make: impl Fn(ComponentBuilder) -> Component) -> Template {
        let one = |id: &str, row: u16, action: AppAction| {
            make(
                ComponentBuilder::button(id)
                    .at(row, 0)
                    .label("Its name")
                    .tap(Action::App(action)),
            )
        };
        TemplateFixture::new()
            .page(vec![
                one("lock", 0, AppAction::ToggleLock),
                one("mouse", 1, AppAction::ToggleMouseGuard),
            ])
            .sidebar(vec![
                one("side_lock", 0, AppAction::ToggleLock),
                one("side_mouse", 1, AppAction::ToggleMouseGuard),
            ])
            .builder()
            .theme(toned_catalog().defaults())
            .images(["off", "on"].map(asset).to_vec())
            .build()
            .unwrap()
    }

    fn asset(name: &str) -> plinth_domain::ImageAsset {
        use plinth_domain::{ImageAsset, ImageKind, ImageOrigin, ImagePath};
        ImageAsset {
            origin: ImageOrigin::File(ImagePath::parse(&format!("{name}.png")).unwrap()),
            kind: ImageKind::Png,
            animated: false,
            width: 1,
            height: 1,
            bytes: Vec::new().into(),
        }
    }

    /// The button `id` as it is seen, on the page or in the sidebar.
    fn seen(template: &Template, state: &RuntimeState, mouse: bool, id: &str) -> ComponentView {
        let view = query_render_state(template, state, 1, mouse);
        let all = view.view.page.components.into_iter().chain(view.sidebar);
        let mut found = all.filter(|c| c.id == id);
        found.next().unwrap()
    }

    /// The colours it is sent with, by the end of their names: `background-toggled`.
    fn colours_of(view: &ComponentView) -> BTreeMap<String, String> {
        view.style
            .iter()
            .map(|var| {
                let name = var.name.strip_prefix("--plinth-color-button-").unwrap();
                (name.to_string(), var.value.clone())
            })
            .collect()
    }

    fn map(all: &[(&str, &str)]) -> BTreeMap<String, String> {
        all.iter()
            .map(|(name, value)| (name.to_string(), value.to_string()))
            .collect()
    }

    /// Off, an icon and the tone `danger`. On, another icon, an image, a name, the tone `success` and a
    /// background of its own.
    fn with_both(builder: ComponentBuilder) -> Component {
        let on = plinth_domain::show::Face {
            label: Some("While it is on".into()),
            icon: Some(ImageRef(1)),
            image: Some(ImageRef(1)),
            tone: Some(Tone::Success),
            style: red_background(),
            ..face_on(true)
        };
        let mut button = builder
            .icon(ImageRef(0))
            .show(toggle_with(vec![on]))
            .build();
        button.tone = Some(Tone::Danger);
        button
    }

    /// The colours of `danger`, at rest, and those of `success` as they go on what is on.
    const DANGER_OFF: [(&str, &str); 6] = [
        ("background-rest", "#491d20"),
        ("text-rest", "#f7e3e5"),
        ("secondary-text-rest", "#f7e3e5"),
        ("icon-rest", "#f7e3e5"),
        ("border", "#e23645"),
        ("background-pressed", "#63272c"),
    ];
    const SUCCESS_ON: [(&str, &str); 5] = [
        ("background-toggled", "#7a1f1f"),
        ("text-toggled", "#e3f7ea"),
        ("secondary-text-toggled", "#e3f7ea"),
        ("icon-toggled", "#e3f7ea"),
        ("border", "#36e270"),
    ];

    fn assert_off(view: &ComponentView) {
        assert_eq!(view.label.as_deref(), Some("Its name"), "{}", view.id);
        assert_eq!(view.icon_id.as_deref(), Some("t1i0"), "{}", view.id);
        assert_eq!(view.image_id, None, "{}", view.id);
        assert_eq!(colours_of(view), map(&DANGER_OFF), "{}", view.id);
    }

    fn assert_on(view: &ComponentView) {
        assert_eq!(view.label.as_deref(), Some("While it is on"), "{}", view.id);
        assert_eq!(view.icon_id.as_deref(), Some("t1i1"), "{}", view.id);
        assert_eq!(view.image_id.as_deref(), Some("t1i1"), "{}", view.id);
        assert_eq!(colours_of(view), map(&SUCCESS_ON), "{}", view.id);
        assert!(view.enabled, "{}", view.id);
    }

    #[test]
    fn the_lock_shows_its_on_state_while_locked() {
        let template = with_panel_toggles(with_both);
        let mut state = RuntimeState::new(SidebarSide::Right, page_id(0));
        let locks = |state: &RuntimeState| {
            ["lock", "side_lock"].map(|id| seen(&template, state, false, id))
        };
        locks(&state).iter().for_each(assert_off);
        // However it is turned on, by either of its buttons or by none, both are seen on.
        let (result, _) = press_with(&template, &mut state, "lock", Gesture::Tap);
        assert!(result.is_ok(), "{result:?}");
        assert!(state.is_locked());
        locks(&state).iter().for_each(assert_on);
        let (result, _) = press_with(&template, &mut state, "side_lock", Gesture::Tap);
        assert!(result.is_ok(), "{result:?}");
        locks(&state).iter().for_each(assert_off);
        toggle_lock(&mut state);
        locks(&state).iter().for_each(assert_on);
        // The mouse is another thing.
        for id in ["mouse", "side_mouse"] {
            assert_off(&seen(&template, &state, false, id));
        }
        // Another template starts with it off.
        let state = RuntimeState::new(SidebarSide::Right, page_id(0));
        locks(&state).iter().for_each(assert_off);
    }

    #[test]
    fn the_mouse_button_follows_the_setting() {
        let template = with_panel_toggles(with_both);
        let mut state = RuntimeState::new(SidebarSide::Right, page_id(0));
        for id in ["mouse", "side_mouse"] {
            assert_off(&seen(&template, &state, false, id));
            assert_on(&seen(&template, &state, true, id));
        }
        // It is the setting that says it, and not the tap, which leaves that to who calls.
        let (result, _) = press_with(&template, &mut state, "mouse", Gesture::Tap);
        assert!(result.unwrap().toggle_mouse_guard);
        assert_off(&seen(&template, &state, false, "mouse"));
        assert_on(&seen(&template, &state, true, "side_mouse"));
        for id in ["lock", "side_lock"] {
            assert_off(&seen(&template, &state, true, id));
        }
    }

    #[test]
    fn a_tap_does_not_count_on_the_lock() {
        let template = with_panel_toggles(with_both);
        let mut state = RuntimeState::new(SidebarSide::Right, page_id(0));
        for id in ["lock", "mouse", "side_lock", "side_mouse", "lock"] {
            let (result, sent) = press_with(&template, &mut state, id, Gesture::Tap);
            assert!(result.is_ok(), "{id}: {result:?}");
            assert_eq!(sent, vec![], "{id}");
            assert_eq!(state.reading(&ComponentId::new(id)), None, "{id}");
        }
        assert!(state.readings().is_empty());
        assert!(state.is_locked(), "three taps are on, off and on");
        assert_on(&seen(&template, &state, false, "lock"));

        // Nor is what was kept of another button with its id: what it turns is what says it.
        let mut state = RuntimeState::new(SidebarSide::Right, page_id(0));
        for id in ["lock", "mouse"] {
            state.set_reading(ComponentId::new(id), Reading::Toggle(true));
            assert_off(&seen(&template, &state, false, id));
        }
    }

    #[test]
    fn reading_now_is_what_the_panel_has() {
        let template = with_panel_toggles(with_both);
        let mut state = RuntimeState::new(SidebarSide::Right, page_id(0));
        let of = |id: &str| template.find_component(&ComponentId::new(id)).unwrap();
        let toggle = |on| Some(Reading::Toggle(on));
        assert_eq!(reading_now(of("lock"), &state, true), toggle(false));
        assert_eq!(reading_now(of("mouse"), &state, true), toggle(true));
        assert_eq!(reading_now(of("mouse"), &state, false), toggle(false));
        toggle_lock(&mut state);
        assert_eq!(reading_now(of("lock"), &state, false), toggle(true));

        // Any other has its own.
        let other = full_screen().build();
        assert_eq!(reading_now(&other, &state, true), None);
        state.switch_toggle(&other.id);
        assert_eq!(reading_now(&other, &state, false), toggle(true));
    }

    #[test]
    fn what_on_does_not_say_is_of_off() {
        let danger_on = |border: &str| {
            map(&[
                ("background-toggled", "#491d20"),
                ("text-toggled", "#f7e3e5"),
                ("secondary-text-toggled", "#f7e3e5"),
                ("icon-toggled", "#f7e3e5"),
                ("border", border),
            ])
        };
        let mut state = RuntimeState::new(SidebarSide::Right, page_id(0));
        toggle_lock(&mut state);
        // Only an image: the name, the icon and the colours are those it has while it is off.
        let template = with_panel_toggles(|builder| {
            let mut button = with_both(builder);
            button.show = Some(toggle_with(vec![plinth_domain::show::Face {
                image: Some(ImageRef(1)),
                ..face_on(true)
            }]));
            button
        });
        for id in ["lock", "side_lock", "mouse", "side_mouse"] {
            let on = seen(&template, &state, true, id);
            assert_eq!(on.label.as_deref(), Some("Its name"), "{id}");
            assert_eq!(on.icon_id.as_deref(), Some("t1i0"), "{id}");
            assert_eq!(on.image_id.as_deref(), Some("t1i1"), "{id}");
            assert_eq!(colours_of(&on), danger_on("#e23645"), "{id}");
        }

        // Written the other way round, only what it is off: the button itself is how it is on.
        let template = with_panel_toggles(|builder| {
            let mut button = with_both(builder);
            button.show = Some(toggle_with(vec![plinth_domain::show::Face {
                label: Some("While it is off".into()),
                tone: Some(Tone::Success),
                ..face_on(false)
            }]));
            button
        });
        let on = seen(&template, &state, false, "lock");
        assert_eq!(on.label.as_deref(), Some("Its name"));
        assert_eq!(colours_of(&on), danger_on("#e23645"));
        let off = seen(&template, &state, false, "mouse");
        assert_eq!(off.label.as_deref(), Some("While it is off"));
        assert_eq!(colours_of(&off)["background-rest"], "#1d492c");
        assert!(!colours_of(&off)
            .keys()
            .any(|name| name.ends_with("toggled")));
    }

    /// As any template before: its own colours are those of rest, and on it is the theme's.
    #[test]
    fn without_a_state_of_its_own_the_theme_says() {
        let template = with_panel_toggles(|builder| {
            let mut button = builder.build();
            button.tone = Some(Tone::Danger);
            button
        });
        let mut state = RuntimeState::new(SidebarSide::Right, page_id(0));
        for on in [false, true] {
            if on {
                toggle_lock(&mut state);
            }
            for id in ["lock", "side_lock", "mouse", "side_mouse"] {
                let view = seen(&template, &state, on, id);
                assert_eq!(colours_of(&view), map(&DANGER_OFF), "{id}, {on}");
            }
        }
    }

    /// One that counts its taps has its states as before, and is never painted as on.
    #[test]
    fn a_button_that_counts_its_taps_keeps_its_colours_at_rest() {
        let mut counts = full_screen().build();
        counts.tone = Some(Tone::Danger);
        let template = TemplateFixture::new()
            .page(vec![counts])
            .builder()
            .theme(toned_catalog().defaults())
            .build()
            .unwrap();
        let mut state = RuntimeState::new(SidebarSide::Right, page_id(0));
        state.switch_toggle(&ComponentId::new("full_screen"));
        let on = seen(&template, &state, true, "full_screen");
        assert_eq!(on.label.as_deref(), Some("Exit full screen"));
        assert_eq!(colours_of(&on), map(&DANGER_OFF));
    }

    // --- Widgets ---

    /// The colours of [`toned_catalog`], and those of the tone `warning`.
    fn catalog_with_warning() -> plinth_domain::ThemeCatalog {
        use plinth_domain::{Srgb8, ThemeCatalog, TokenPath, TokenRule, TokenSpec, TokenValue};
        let mut specs = toned_catalog().specs().to_vec();
        for (path, (r, g, b)) in [
            ("color.tone.warning.background.rest", (0x49, 0x3a, 0x1d)),
            ("color.tone.warning.background.pressed", (0x63, 0x4f, 0x27)),
            ("color.tone.warning.text", (0xf7, 0xf0, 0xe3)),
            ("color.tone.warning.border", (0xe2, 0xa6, 0x36)),
        ] {
            specs.push(TokenSpec {
                path: TokenPath::new(path).unwrap(),
                default: TokenValue::Color(Srgb8 { r, g, b }.into()),
                themeable: false,
                fixed: false,
                rule: TokenRule::Any,
                alias: None,
            });
        }
        ThemeCatalog::new(specs).unwrap()
    }

    /// A button `cpu` with `widget`, the tone `success`, a background, a text and
    /// a border of its own, and a picture; as it is seen with the CPU at `cpu`,
    /// or before it is read.
    fn meter_seen(look: &str, cpu: Option<u8>) -> ComponentView {
        use crate::testing::FakeWidgets;
        use plinth_domain::testing::{choice, performance_meter, values, word};
        use plinth_domain::{ParamValue, Readings, WidgetAsk, WidgetUse};

        let catalog = catalog_with_warning();
        let own = |path: &str, grey: u8| {
            let colour = plinth_domain::Srgb8 {
                r: grey,
                g: grey,
                b: grey,
            };
            (
                path.to_string(),
                plinth_domain::TokenValue::Color(colour.into()),
            )
        };
        let widget = WidgetUse {
            look: Some(word(look)),
            ..performance_meter(&[])
        };
        let mut button = ComponentBuilder::button("cpu")
            .no_tap()
            .label("CPU")
            .image(ImageRef(0))
            .widget(widget.clone())
            .build();
        button.tone = Some(plinth_domain::theme::Tone::Success);
        button.style = catalog
            .resolve_partial(vec![
                own("color.button.background.rest", 0x11),
                own("color.button.text.rest", 0xee),
                own("color.button.border", 0x77),
            ])
            .unwrap();
        let template = TemplateFixture::new()
            .page(vec![button])
            .builder()
            .theme(catalog.defaults())
            .images(vec![asset("own.png")])
            .build()
            .unwrap();

        let mut state = RuntimeState::new(SidebarSide::Right, page_id(0));
        if cpu.is_some() {
            let number = ParamValue::Number;
            let ask = WidgetAsk {
                name: widget.name,
                params: values(&[("measure", choice("cpu")), ("unit", choice("percent"))]),
                settings: values(&[
                    ("cpu_warn", number(70)),
                    ("cpu_alarm", number(80)),
                    ("memory_warn", number(85)),
                    ("memory_alarm", number(95)),
                ]),
                readings: Readings { cpu, memory: None },
            };
            let answer = FakeWidgets::measured(&ask);
            state.set_widget(ComponentId::new("cpu"), ask, answer);
        }
        let seen = query_render_state_with(&template, &state, 1, false, &FakeWidgets::new());
        seen.view.page.components[0].clone()
    }

    /// The background, the text and the border it is drawn with.
    fn key_of(view: &ComponentView) -> [String; 3] {
        let colours = colours_of(view);
        ["background-rest", "text-rest", "border"].map(|name| colours[name].clone())
    }

    const OWN: [&str; 3] = ["#111111", "#eeeeee", "#777777"];

    /// C4: red, though the button has a tone and three colours of its own.
    #[test]
    fn the_alarm_wins_over_the_colours_of_the_button() {
        assert_eq!(key_of(&meter_seen("radar", Some(79))), OWN);
        for cpu in [80, 100] {
            assert_eq!(
                key_of(&meter_seen("radar", Some(cpu))),
                ["#491d20", "#f7e3e5", "#e23645"],
                "{cpu}"
            );
        }
        // Before it is read, as it is written.
        assert_eq!(key_of(&meter_seen("radar", None)), OWN);
    }

    /// It would hide the red.
    #[test]
    fn the_picture_of_the_button_goes_in_the_alarm() {
        let own = Some(image_id(1, ImageRef(0)));
        for cpu in [None, Some(46), Some(74)] {
            assert_eq!(meter_seen("radar", cpu).image_id, own, "{cpu:?}");
        }
        assert_eq!(meter_seen("radar", Some(91)).image_id, None);
    }

    /// Only in the looks that say so; not in the radar.
    #[test]
    fn the_warning_changes_the_key_only_if_its_look_says_so() {
        assert_eq!(key_of(&meter_seen("radar", Some(74))), OWN);
        let gauge = meter_seen("gauge", Some(74));
        assert_eq!(key_of(&gauge), ["#493a1d", "#f7f0e3", "#e2a636"]);
        assert_eq!(gauge.image_id, None);
        assert_eq!(key_of(&meter_seen("gauge", Some(69))), OWN);
    }

    #[test]
    fn a_template_without_widgets_is_drawn_as_always() {
        let template = with_system();
        let state = RuntimeState::new(SidebarSide::Right, page_id(0));
        assert_eq!(
            query_render_state_with(
                &template,
                &state,
                3,
                true,
                &crate::testing::FakeWidgets::new()
            ),
            query_render_state(&template, &state, 3, true)
        );
    }

    /// What a button with colours of its own keeps of them in the alarm would be
    /// seen as it is touched.
    #[test]
    fn a_key_in_the_alarm_is_red_as_it_is_touched_too() {
        let pressed = |view: &ComponentView| colours_of(view)["background-pressed"].clone();
        // That of its tone, `success`.
        assert_eq!(pressed(&meter_seen("radar", Some(79))), "#27633b");
        assert_eq!(pressed(&meter_seen("radar", Some(80))), "#63272c");
    }

    /// Without a widget of that name there is no drawing and nothing of the key
    /// changes, whatever it was told before.
    #[test]
    fn a_widget_nobody_has_has_no_drawing() {
        use plinth_domain::testing::performance_meter;

        let button = ComponentBuilder::button("cpu")
            .no_tap()
            .widget(performance_meter(&[]))
            .build();
        let template = TemplateFixture::new().page(vec![button]).build();
        let state = RuntimeState::new(SidebarSide::Right, page_id(0));
        let seen = query_render_state(&template, &state, 1, false);
        assert_eq!(
            seen.view.page.components[0].widget,
            Some(WidgetView {
                look: String::new(),
                shape: Shape::Square,
                level: Level::Ok,
                numbers: BTreeMap::new(),
                parts: BTreeMap::new(),
                value: None,
                hide_value: false,
            })
        );
    }
}
