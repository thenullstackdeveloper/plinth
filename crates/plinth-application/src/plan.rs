//! A press as data. `compile` turns an action into a `Plan`: every batch of
//! keys and every app action, each at its time from the start of the press.
//! It needs no clock and changes nothing, so a press that cannot go through
//! (a game action with no key, an app action the state refuses) fails here,
//! before anything is sent. `run_plan` then carries the plan out.

use std::time::Duration;

use plinth_domain::{
    limits, Action, AppAction, DomainError, GameAction, KeyBinding, LockRule, NavTransition,
    RuntimeState, ScanCode, Sequence, Step, Template,
};

use crate::ports::{
    Clock, GameKeybindProvider, InputError, InputSender, KeyEvent, KeyValue, ResolveError,
};
use crate::usecases::{AppError, Outcome};

/// What a press does, in order: the timed operations, then `on_success`
/// once they all went through.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Plan {
    pub ops: Vec<TimedOp>,
    /// What follows the operations, as a folder's `after_press` asks:
    ///
    /// - it runs only if every operation went through; a failed send
    ///   leaves the state as it was;
    /// - its navigation sets the transition of the answer;
    /// - it never holds `Quit`;
    /// - it is applied as the lock blocks it: it never moves while locked.
    pub on_success: Vec<AppAction>,
}

/// One operation, `at` its time from the start of the plan.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TimedOp {
    pub at: Duration,
    pub op: Op,
}

/// One batch of keys for the input layer, or one app action for the state
/// with what the lock does to it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Op {
    Emit(Vec<KeyEvent>),
    Apply(AppAction, LockRule),
}

/// Compiles `action` to its plan, without a clock and without changing
/// anything.
///
/// - A game action resolves through `provider` and a literal `keys` action
///   through [`KeyBinding::from_macro`]; both expand to `Emit`s only. A game
///   action with no key is `AppError::Domain(ActionNotBound)`.
/// - An app action is tried with `rule`, what the lock does to the button,
///   on a copy of `state` first, so a refusal is the exact one `apply`
///   would give; the plan is that one `Apply` at 0, carrying `rule`.
/// - A sequence is its steps in order. A key or game step starts
///   [`limits::MACRO_STROKE_GAP`] after the key or game step right before it
///   ends, and a wait adds its time instead of that gap. A panel step is an
///   `Apply` with `rule` at the time it is reached: it takes no time and
///   keeps the gap. The press is atomic: every game step is resolved and
///   every panel step is tried, in order on a copy of `state`, before the
///   plan is returned, and a plan that would end after [`limits::MAX_PLAN`]
///   with the real keys of its game steps is
///   `AppError::Domain(PressTooSlow)`.
///
/// `rule` does not stop keys here: `press` checks it before it compiles.
///
/// A `hold` compiles to an empty plan: `press` holds its key down and lets
/// it go, without a plan. A `loop` compiles to one round of its body, as a
/// sequence: `build` keeps panel steps out of it. A `repeat` compiles to
/// its keys once, as `keys` do.
///
/// Each step does exactly one thing: an app step never reaches the input
/// layer and a key step never touches the state. A plan may hold both.
pub fn compile<P: GameKeybindProvider>(
    action: &Action,
    rule: LockRule,
    provider: &P,
    state: &RuntimeState,
    template: &Template,
) -> Result<Plan, AppError> {
    let ops = match action {
        Action::App(app) => {
            state.clone().apply(app, template, rule)?;
            vec![TimedOp {
                at: Duration::ZERO,
                op: Op::Apply(app.clone(), rule),
            }]
        }
        Action::Game(game) => binding_ops(&resolve_binding(provider, game)?, Duration::ZERO).0,
        Action::Keys(keys) => binding_ops(&KeyBinding::from_macro(keys), Duration::ZERO).0,
        // Its keys once: what a tap sends, and what `press` hands to the
        // `Background` for the pointer going down.
        Action::Repeat(repeat) => {
            binding_ops(&KeyBinding::from_macro(&repeat.keys), Duration::ZERO).0
        }
        Action::Sequence(sequence) => sequence_ops(sequence, rule, provider, state, template)?,
        // A held key is no plan: it has no end. `press` holds it and lets it go.
        Action::Hold(_) => Vec::new(),
        // One round of a loop: `press` hands it to the `Background`.
        Action::Loop(looped) => sequence_ops(&looped.body, rule, provider, state, template)?,
    };
    Ok(Plan {
        ops,
        on_success: Vec::new(),
    })
}

fn resolve_binding<P: GameKeybindProvider>(
    provider: &P,
    game: &GameAction,
) -> Result<KeyBinding, AppError> {
    provider.resolve(game).map_err(|e| match e {
        ResolveError::NotBound(g) => AppError::Domain(DomainError::ActionNotBound(g.0)),
        other => AppError::Resolve(other),
    })
}

/// The operations of a sequence, each at its time, as [`compile`] says.
/// Every game step is resolved and every panel step is tried, in order on
/// one copy of `state` and with `rule`, before the plan is returned: one
/// that does not go through fails the whole press, and nothing is sent.
fn sequence_ops<P: GameKeybindProvider>(
    sequence: &Sequence,
    rule: LockRule,
    provider: &P,
    state: &RuntimeState,
    template: &Template,
) -> Result<Vec<TimedOp>, AppError> {
    let mut ops = Vec::new();
    let mut at = Duration::ZERO;
    let mut keys_before = false;
    let mut trial = state.clone();
    for step in sequence.steps() {
        let binding = match step {
            Step::Keys { .. } => step.binding().expect("a key step has a binding"),
            Step::Game(game) => resolve_binding(provider, game)?,
            Step::Wait(wait) => {
                at += *wait;
                keys_before = false;
                continue;
            }
            Step::App(app) => {
                trial.apply(app, template, rule)?;
                ops.push(TimedOp {
                    at,
                    op: Op::Apply(app.clone(), rule),
                });
                continue;
            }
        };
        if keys_before {
            at += limits::MACRO_STROKE_GAP;
        }
        let (step_ops, end) = binding_ops(&binding, at);
        ops.extend(step_ops);
        at = end;
        keys_before = true;
    }
    if at > limits::MAX_PLAN {
        return Err(DomainError::PressTooSlow {
            ms: u64::try_from(at.as_millis()).unwrap_or(u64::MAX),
            max: u64::try_from(limits::MAX_PLAN.as_millis()).unwrap_or(u64::MAX),
        }
        .into());
    }
    Ok(ops)
}

/// The batches of a binding, each at its time, and where it ends: the time
/// its last key comes up. The first stroke starts at `start` and each next
/// one `gap` after the end of the one before.
///
/// A stroke without modifiers is one batch at its start if it is a tap (key
/// down, key up), or two if it is held: the key down at its start and up
/// `hold` later, where it ends.
///
/// A chord with modifiers is paced so a game that reads the keyboard once
/// per frame sees them, with `S` = [`limits::MODIFIER_SETTLE`]: the
/// modifiers down in order at its start, the key down `S` later, the key up
/// after its `hold` (or `S` for a tap), and the modifiers up in reverse `S`
/// after that, where it ends. Every modifier moves in the same batch.
fn binding_ops(binding: &KeyBinding, start: Duration) -> (Vec<TimedOp>, Duration) {
    let mut ops = Vec::new();
    let mut start = start;
    for (i, stroke) in binding.strokes().iter().enumerate() {
        if i > 0 {
            start += binding.gap();
        }
        let mut emit = |at: Duration, events: Vec<KeyEvent>| {
            ops.push(TimedOp {
                at,
                op: Op::Emit(events),
            })
        };
        let chord = stroke.chord();
        let key = chord.key();
        if chord.modifiers().is_empty() {
            if stroke.hold().is_zero() {
                emit(start, vec![KeyEvent::down(key), KeyEvent::up(key)]);
            } else {
                emit(start, vec![KeyEvent::down(key)]);
                start += stroke.hold();
                emit(start, vec![KeyEvent::up(key)]);
            }
            continue;
        }
        let settle = limits::MODIFIER_SETTLE;
        let hold = if stroke.hold().is_zero() {
            settle
        } else {
            stroke.hold()
        };
        let modifiers_down = chord.modifiers().iter().copied().map(KeyEvent::down);
        let modifiers_up = chord.modifiers().iter().rev().copied().map(KeyEvent::up);
        emit(start, modifiers_down.collect());
        start += settle;
        emit(start, vec![KeyEvent::down(key)]);
        start += hold;
        emit(start, vec![KeyEvent::up(key)]);
        start += settle;
        emit(start, modifiers_up.collect());
    }
    (ops, start)
}

/// The keys a plan has sent down and not yet up, in the order they went
/// down, so a plan that fails halfway can release them.
#[derive(Debug, Default)]
pub struct KeyTracker {
    down: Vec<ScanCode>,
}

impl KeyTracker {
    pub fn new() -> Self {
        Self::default()
    }

    /// Takes note of a batch the input layer accepted.
    pub fn sent(&mut self, events: &[KeyEvent]) {
        for event in events {
            match event.value {
                KeyValue::Down => {
                    if !self.down.contains(&event.code) {
                        self.down.push(event.code);
                    }
                }
                KeyValue::Up => self.down.retain(|code| *code != event.code),
            }
        }
    }

    /// The ups of every key still down, the last one down first.
    pub fn releases(&self) -> Vec<KeyEvent> {
        self.down.iter().rev().copied().map(KeyEvent::up).collect()
    }
}

/// Carries `plan` out: the operations in order, each after a wait of the
/// difference between its `at` and the one before (a wait of zero is never
/// asked of the clock); an `Emit` goes to `input` and an `Apply` to
/// `state.apply` with its rule. Then `on_success`, in order and with
/// `LockRule::Blocks`, only if every operation went through: the first error
/// stops the plan before it. A refusal in `on_success` is returned, and what
/// was sent stays sent.
///
/// No key is left down: a [`KeyTracker`] follows every batch that went
/// out, and when an operation fails, the ups of the keys still down go out
/// in one batch, the last one down first, before the error is returned. If
/// that batch fails too, the first error is the one returned.
///
/// The outcome's transition is the last applied one, so the navigation of
/// `on_success` sets it (`None` if nothing moved), `quit` says whether a
/// `Quit` was applied, which `on_success` never holds, `toggle_mouse_guard`
/// whether a `ToggleMouseGuard` was, and `launch` names the launcher of a
/// `Launch` applied. Only a whole action is either of the last two: the host
/// flips the setting and opens the launcher, never the plan.
pub fn run_plan<I: InputSender, C: Clock>(
    plan: &Plan,
    state: &mut RuntimeState,
    template: &Template,
    input: &I,
    clock: &C,
) -> Result<Outcome, AppError> {
    let mut outcome = Outcome {
        transition: NavTransition::None,
        quit: false,
        toggle_mouse_guard: false,
        launch: None,
    };
    let mut apply =
        |app: &AppAction, rule: LockRule, state: &mut RuntimeState| -> Result<(), AppError> {
            outcome.transition = state.apply(app, template, rule)?;
            outcome.quit |= *app == AppAction::Quit;
            outcome.toggle_mouse_guard |= *app == AppAction::ToggleMouseGuard;
            if let AppAction::Launch(name) = app {
                outcome.launch = Some(name.clone());
            }
            Ok(())
        };
    let mut tracker = KeyTracker::new();
    let mut prev = Duration::ZERO;
    for timed in &plan.ops {
        if timed.at > prev {
            clock.sleep(timed.at - prev);
        }
        prev = timed.at;
        let done = match &timed.op {
            Op::Emit(events) => input
                .emit(events)
                .map(|()| tracker.sent(events))
                .map_err(AppError::from),
            Op::Apply(app, rule) => apply(app, *rule, state),
        };
        if let Err(error) = done {
            let releases = tracker.releases();
            if !releases.is_empty() {
                // The first error wins over a failed release.
                let _ = input.emit(&releases);
            }
            return Err(error);
        }
    }
    for app in &plan.on_success {
        apply(app, LockRule::Blocks, state)?;
    }
    Ok(outcome)
}

/// Sends `plan`, a plan of keys and waits only such as one round of a
/// loop, as [`run_plan`] does without a state: each batch to `input` after
/// a wait of the difference between its `at` and the one before (a wait of
/// zero is never asked of the clock). A panel step has no state to change
/// here, so `compile` never puts one in such a plan and this skips it.
///
/// No key is left down: a [`KeyTracker`] follows every batch that went
/// out, and when one fails, the ups of the keys still down go out in one
/// batch, the last one down first, before the error is returned. If that
/// batch fails too, the first error is the one returned.
pub fn send_plan<I, C>(plan: &Plan, input: &I, clock: &C) -> Result<(), InputError>
where
    I: InputSender + ?Sized,
    C: Clock + ?Sized,
{
    send_plan_until(plan, input, |wait| {
        clock.sleep(wait);
        true
    })
    .map(|_| ())
}

/// How a plan sent by [`send_plan_until`] ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sent {
    /// Every batch went out.
    Done,
    /// A wait said to stop: what was down went up, and nothing else.
    Stopped,
}

/// Sends `plan` as [`send_plan`] does, but each wait goes to `wait`, which
/// waits that long and answers whether to go on: a stop may come in the
/// middle of a wait. On a stop, the ups of the keys still down go out in
/// one batch, the last one down first (a held key before its modifiers),
/// nothing else of the plan is sent, and it answers [`Sent::Stopped`]. A
/// send that fails releases and answers as [`send_plan`]; so does a failed
/// release on a stop.
pub fn send_plan_until<I, W>(plan: &Plan, input: &I, mut wait: W) -> Result<Sent, InputError>
where
    I: InputSender + ?Sized,
    W: FnMut(Duration) -> bool,
{
    let mut tracker = KeyTracker::new();
    let mut prev = Duration::ZERO;
    for timed in &plan.ops {
        let Op::Emit(events) = &timed.op else {
            continue;
        };
        if timed.at > prev && !wait(timed.at - prev) {
            let releases = tracker.releases();
            if !releases.is_empty() {
                input.emit(&releases)?;
            }
            return Ok(Sent::Stopped);
        }
        prev = timed.at;
        if let Err(error) = input.emit(events) {
            let releases = tracker.releases();
            if !releases.is_empty() {
                // The first error wins over a failed release.
                let _ = input.emit(&releases);
            }
            return Err(error);
        }
        tracker.sent(events);
    }
    Ok(Sent::Done)
}

#[cfg(all(test, feature = "testing"))]
mod tests {
    use super::*;
    use crate::testing::{
        Entry, FailingInputSender, FakeClock, FakeInputSender, FakeKeybindProvider, Timeline,
    };
    use plinth_domain::testing::{ComponentBuilder, TemplateFixture};
    use plinth_domain::{
        ActionCatalog, ActionId, KeyChord, KeyMacro, NavIntent, PageId, Refusal, ScanCode,
        Sequence, SidebarSide, Step, Stroke,
    };

    fn ms(ms: u64) -> Duration {
        Duration::from_millis(ms)
    }

    fn down(code: u16) -> KeyEvent {
        KeyEvent::down(ScanCode(code))
    }

    fn up(code: u16) -> KeyEvent {
        KeyEvent::up(ScanCode(code))
    }

    fn emit_at(at: Duration, events: &[KeyEvent]) -> TimedOp {
        TimedOp {
            at,
            op: Op::Emit(events.to_vec()),
        }
    }

    fn next_page() -> AppAction {
        AppAction::Navigate(NavIntent::NextPage)
    }

    /// Two pages with one button each.
    fn template() -> Template {
        let button = |id: &str| {
            ComponentBuilder::button(id)
                .at(0, 0)
                .label(id)
                .tap(Action::App(next_page()))
                .build()
        };
        TemplateFixture::new()
            .page(vec![button("a")])
            .page(vec![button("b")])
            .build()
    }

    fn on_page(n: usize) -> RuntimeState {
        let template = template();
        let mut state = RuntimeState::new(SidebarSide::Right, template.home().clone());
        state
            .apply(
                &AppAction::Navigate(NavIntent::GoToPage(
                    PageId::declared(&format!("p{n}")).unwrap(),
                )),
                &template,
                LockRule::Blocks,
            )
            .unwrap();
        state
    }

    fn locked(mut state: RuntimeState) -> RuntimeState {
        state.toggle_lock();
        state
    }

    /// `v_bound` holds shift for 80 ms, then taps T; `v_map` taps M;
    /// `v_slow` holds Q for 3000 ms; `v_unbound` has no key.
    fn provider() -> FakeKeybindProvider {
        FakeKeybindProvider::new(
            vec![
                (
                    GameAction(ActionId::new("v_bound")),
                    KeyBinding::new(vec![
                        Stroke::held(KeyChord::single(ScanCode(42)), ms(80)),
                        Stroke::tap(KeyChord::single(ScanCode(20))),
                    ])
                    .unwrap(),
                ),
                (
                    GameAction(ActionId::new("v_map")),
                    KeyBinding::single_press(ScanCode(50)),
                ),
                (
                    GameAction(ActionId::new("v_slow")),
                    KeyBinding::new(vec![Stroke::held(KeyChord::single(ScanCode(16)), ms(3000))])
                        .unwrap(),
                ),
            ],
            ActionCatalog::from_actions(
                ["v_bound", "v_map", "v_slow", "v_unbound"].map(ActionId::new),
            ),
        )
    }

    /// `action` compiled with the rule a button that does not say would have.
    fn compiled(action: &Action, state: &RuntimeState) -> Result<Plan, AppError> {
        compile(
            action,
            LockRule::default_for(action),
            &provider(),
            state,
            &template(),
        )
    }

    #[test]
    fn a_game_action_compiles_to_its_timed_batches() {
        let action = Action::Game(GameAction(ActionId::new("v_bound")));
        let plan = compiled(&action, &on_page(0)).unwrap();
        assert_eq!(
            plan,
            Plan {
                ops: vec![
                    emit_at(ms(0), &[down(42)]),
                    emit_at(ms(80), &[up(42)]),
                    emit_at(ms(80), &[down(20), up(20)]),
                ],
                on_success: vec![],
            }
        );
    }

    #[test]
    fn a_macro_compiles_with_30_ms_gaps() {
        let steps = [2, 3, 4].map(|code| KeyChord::single(ScanCode(code)));
        let action = Action::Keys(KeyMacro::new(steps.to_vec()).unwrap());
        let plan = compiled(&action, &on_page(0)).unwrap();
        assert_eq!(
            plan,
            Plan {
                ops: vec![
                    emit_at(ms(0), &[down(2), up(2)]),
                    emit_at(ms(30), &[down(3), up(3)]),
                    emit_at(ms(60), &[down(4), up(4)]),
                ],
                on_success: vec![],
            }
        );
    }

    fn chord(modifiers: &[u16], key: u16) -> KeyChord {
        KeyChord::new(
            modifiers.iter().copied().map(ScanCode).collect(),
            ScanCode(key),
        )
        .unwrap()
    }

    /// A template's `keys:` of `steps`, as a press sends it.
    fn macro_ops(steps: Vec<KeyChord>) -> Vec<TimedOp> {
        binding_ops(
            &KeyBinding::from_macro(&KeyMacro::new(steps).unwrap()),
            Duration::ZERO,
        )
        .0
    }

    #[test]
    fn a_chord_waits_for_its_modifiers() {
        assert_eq!(
            macro_ops(vec![chord(&[42], 2)]),
            vec![
                emit_at(ms(0), &[down(42)]),
                emit_at(ms(40), &[down(2)]),
                emit_at(ms(80), &[up(2)]),
                emit_at(ms(120), &[up(42)]),
            ]
        );
    }

    #[test]
    fn a_bare_key_is_still_one_batch() {
        assert_eq!(
            macro_ops(vec![KeyChord::single(ScanCode(50))]),
            vec![emit_at(ms(0), &[down(50), up(50)])]
        );
    }

    #[test]
    fn the_gap_counts_from_the_end_of_a_paced_chord() {
        assert_eq!(
            macro_ops(vec![chord(&[42], 2), KeyChord::single(ScanCode(3))]),
            vec![
                emit_at(ms(0), &[down(42)]),
                emit_at(ms(40), &[down(2)]),
                emit_at(ms(80), &[up(2)]),
                emit_at(ms(120), &[up(42)]),
                emit_at(ms(150), &[down(3), up(3)]),
            ]
        );
    }

    #[test]
    fn a_held_chord_keeps_its_hold() {
        let binding = KeyBinding::new(vec![Stroke::held(chord(&[29], 2), ms(50))]).unwrap();
        assert_eq!(
            binding_ops(&binding, Duration::ZERO).0,
            vec![
                emit_at(ms(0), &[down(29)]),
                emit_at(ms(40), &[down(2)]),
                emit_at(ms(90), &[up(2)]),
                emit_at(ms(130), &[up(29)]),
            ]
        );
    }

    #[test]
    fn a_chord_with_two_modifiers_moves_them_together() {
        assert_eq!(
            macro_ops(vec![chord(&[29, 42], 2)]),
            vec![
                emit_at(ms(0), &[down(29), down(42)]),
                emit_at(ms(40), &[down(2)]),
                emit_at(ms(80), &[up(2)]),
                emit_at(ms(120), &[up(42), up(29)]),
            ]
        );
    }

    #[test]
    fn an_app_action_compiles_to_one_apply() {
        let plan = compiled(&Action::App(next_page()), &on_page(0)).unwrap();
        assert_eq!(
            plan,
            Plan {
                ops: vec![TimedOp {
                    at: Duration::ZERO,
                    op: Op::Apply(next_page(), LockRule::Blocks),
                }],
                on_success: vec![],
            }
        );
    }

    #[test]
    fn an_unbound_action_does_not_compile() {
        let action = Action::Game(GameAction(ActionId::new("v_unbound")));
        let result = compiled(&action, &on_page(0));
        assert!(
            matches!(
                &result,
                Err(AppError::Domain(DomainError::ActionNotBound(id))) if id.as_str() == "v_unbound"
            ),
            "{result:?}"
        );
    }

    #[test]
    fn a_refused_app_action_does_not_compile() {
        let action = Action::App(next_page());
        let result = compiled(&action, &locked(on_page(0)));
        assert!(
            matches!(result, Err(AppError::Refused(Refusal::LockEngaged))),
            "{result:?}"
        );
        let result = compiled(&action, &on_page(1));
        assert!(
            matches!(result, Err(AppError::Refused(Refusal::Edge))),
            "{result:?}"
        );
    }

    #[test]
    fn run_plan_waits_only_the_difference() {
        let plan = Plan {
            ops: vec![
                emit_at(ms(0), &[down(2)]),
                emit_at(ms(0), &[up(2)]),
                emit_at(ms(30), &[down(3), up(3)]),
                emit_at(ms(80), &[down(4), up(4)]),
            ],
            on_success: vec![],
        };
        let timeline = Timeline::new();
        let mut state = on_page(0);
        run_plan(&plan, &mut state, &template(), &timeline, &timeline).unwrap();
        assert_eq!(
            timeline.entries(),
            vec![
                Entry::Emit(vec![down(2)]),
                Entry::Emit(vec![up(2)]),
                Entry::Sleep(ms(30)),
                Entry::Emit(vec![down(3), up(3)]),
                Entry::Sleep(ms(50)),
                Entry::Emit(vec![down(4), up(4)]),
            ]
        );
    }

    #[test]
    fn on_success_runs_after_the_ops() {
        let plan = Plan {
            ops: vec![emit_at(ms(0), &[down(2), up(2)])],
            on_success: vec![AppAction::ToggleLock],
        };
        let timeline = Timeline::new();
        let mut state = on_page(0);
        run_plan(&plan, &mut state, &template(), &timeline, &timeline).unwrap();
        assert_eq!(timeline.entries(), vec![Entry::Emit(vec![down(2), up(2)])]);
        assert!(state.is_locked());
    }

    #[test]
    fn on_success_never_moves_while_locked() {
        let plan = Plan {
            ops: vec![emit_at(ms(0), &[down(2), up(2)])],
            on_success: vec![next_page()],
        };
        let timeline = Timeline::new();
        let mut state = locked(on_page(0));
        let result = run_plan(&plan, &mut state, &template(), &timeline, &timeline);
        assert!(
            matches!(result, Err(AppError::Refused(Refusal::LockEngaged))),
            "{result:?}"
        );
        assert_eq!(state, locked(on_page(0)), "the view does not move");
        assert_eq!(timeline.entries(), vec![Entry::Emit(vec![down(2), up(2)])]);
    }

    // --- Sequences ---

    const Q: u16 = 16;
    const SHIFT: u16 = 42;
    const M: u16 = 50;
    const B: u16 = 48;

    fn tap_step(code: u16) -> Step {
        Step::Keys {
            keys: KeyMacro::new(vec![KeyChord::single(ScanCode(code))]).unwrap(),
            hold: Duration::ZERO,
        }
    }

    fn held_step(chord: KeyChord, hold: Duration) -> Step {
        Step::Keys {
            keys: KeyMacro::new(vec![chord]).unwrap(),
            hold,
        }
    }

    fn sequence(steps: Vec<Step>) -> Action {
        Action::Sequence(Sequence::new(steps).unwrap())
    }

    /// The timed operations of `steps`, compiled as a button's `steps:`.
    fn sequence_plan(steps: Vec<Step>) -> Vec<TimedOp> {
        compiled(&sequence(steps), &on_page(0)).unwrap().ops
    }

    #[test]
    fn a_sequence_waits_between_its_steps() {
        assert_eq!(
            sequence_plan(vec![tap_step(M), Step::Wait(ms(200)), tap_step(B)]),
            vec![
                emit_at(ms(0), &[down(M), up(M)]),
                emit_at(ms(200), &[down(B), up(B)]),
            ]
        );
    }

    #[test]
    fn a_sequence_holds_a_key() {
        assert_eq!(
            sequence_plan(vec![held_step(KeyChord::single(ScanCode(Q)), ms(800))]),
            vec![emit_at(ms(0), &[down(Q)]), emit_at(ms(800), &[up(Q)])]
        );
    }

    #[test]
    fn a_held_chord_in_a_sequence_settles_its_modifiers() {
        assert_eq!(
            sequence_plan(vec![held_step(chord(&[SHIFT], M), ms(800))]),
            vec![
                emit_at(ms(0), &[down(SHIFT)]),
                emit_at(ms(40), &[down(M)]),
                emit_at(ms(840), &[up(M)]),
                emit_at(ms(880), &[up(SHIFT)]),
            ]
        );
    }

    #[test]
    fn two_key_steps_are_a_gap_apart() {
        assert_eq!(
            sequence_plan(vec![tap_step(M), tap_step(B)]),
            vec![
                emit_at(ms(0), &[down(M), up(M)]),
                emit_at(ms(30), &[down(B), up(B)]),
            ]
        );
    }

    #[test]
    fn the_existing_plans_do_not_move() {
        // A binding started later is the same plan, moved by its start; at
        // 0 it is the plan a press sends today.
        let three = KeyBinding::from_macro(
            &KeyMacro::new(vec![
                KeyChord::single(ScanCode(2)),
                chord(&[SHIFT], 20),
                KeyChord::single(ScanCode(M)),
            ])
            .unwrap(),
        );
        let (at_zero, end_zero) = binding_ops(&three, Duration::ZERO);
        let (later, end_later) = binding_ops(&three, ms(500));
        let moved: Vec<TimedOp> = at_zero
            .iter()
            .map(|op| TimedOp {
                at: op.at + ms(500),
                op: op.op.clone(),
            })
            .collect();
        assert_eq!(later, moved);
        assert_eq!(end_later, end_zero + ms(500));
        assert_eq!(at_zero[0].at, Duration::ZERO);
    }

    #[test]
    fn binding_ops_ends_where_the_binding_says() {
        let bindings = [
            KeyBinding::single_press(ScanCode(M)),
            KeyBinding::from_macro(&KeyMacro::new(vec![chord(&[SHIFT], M)]).unwrap()),
            KeyBinding::new(vec![Stroke::held(chord(&[SHIFT], M), ms(800))]).unwrap(),
            KeyBinding::from_macro(
                &KeyMacro::new(vec![
                    KeyChord::single(ScanCode(2)),
                    chord(&[SHIFT], 20),
                    KeyChord::single(ScanCode(M)),
                ])
                .unwrap(),
            ),
        ];
        for binding in &bindings {
            let (ops, end) = binding_ops(binding, Duration::ZERO);
            assert_eq!(end, binding.duration(), "{binding:?}");
            assert_eq!(end, ops.last().unwrap().at, "{binding:?}");
        }
    }

    #[test]
    fn a_sequence_longer_than_three_seconds_is_refused() {
        // Q held 3000 ms, a gap of 30 ms, then M: the template refuses it
        // when it loads (`template.rs`); compiled anyway, it sends nothing.
        let slow = sequence(vec![
            held_step(KeyChord::single(ScanCode(Q)), ms(3000)),
            tap_step(M),
        ]);
        let result = compiled(&slow, &on_page(0));
        assert!(
            matches!(
                result,
                Err(AppError::Domain(DomainError::PressTooSlow {
                    ms: 3030,
                    max: 3000
                }))
            ),
            "{result:?}"
        );
    }

    #[test]
    fn a_failure_releases_every_key_still_down() {
        let plan = compiled(
            &sequence(vec![held_step(chord(&[SHIFT], M), ms(800))]),
            &on_page(0),
        )
        .unwrap();
        let input = FailingInputSender::failing_at(2);
        let mut state = on_page(0);
        let result = run_plan(&plan, &mut state, &template(), &input, &FakeClock::new());
        // The second batch, M down, fails: shift is still down, so it goes up.
        assert_eq!(input.batches(), vec![vec![down(SHIFT)], vec![up(SHIFT)]]);
        assert!(
            matches!(&result, Err(AppError::Input(e)) if e.to_string() == "emit 2 failed"),
            "{result:?}"
        );
    }

    #[test]
    fn a_failed_release_does_not_hide_the_first_error() {
        let plan = compiled(
            &sequence(vec![held_step(chord(&[SHIFT], M), ms(800))]),
            &on_page(0),
        )
        .unwrap();
        // The third batch, M up, fails, and so does the release after it.
        let input = FailingInputSender::failing_from(3);
        let mut state = on_page(0);
        let result = run_plan(&plan, &mut state, &template(), &input, &FakeClock::new());
        assert!(
            matches!(&result, Err(AppError::Input(e)) if e.to_string() == "emit 3 failed"),
            "{result:?}"
        );
        assert_eq!(input.batches(), vec![vec![down(SHIFT)], vec![down(M)]]);

        let input = FailingInputSender::failing_from(3);
        let result = send_plan(&plan, &input, &FakeClock::new());
        assert!(
            matches!(&result, Err(e) if e.to_string() == "emit 3 failed"),
            "{result:?}"
        );
        assert_eq!(input.batches(), vec![vec![down(SHIFT)], vec![down(M)]]);
    }

    #[test]
    fn a_failure_does_not_release_a_key_that_went_up() {
        let plan = compiled(
            &sequence(vec![held_step(chord(&[SHIFT], M), ms(800))]),
            &on_page(0),
        )
        .unwrap();
        // The fourth batch, shift up, fails: M went up in the third, so only shift goes up.
        let input = FailingInputSender::failing_at(4);
        let mut state = on_page(0);
        let result = run_plan(&plan, &mut state, &template(), &input, &FakeClock::new());
        assert!(
            matches!(&result, Err(AppError::Input(e)) if e.to_string() == "emit 4 failed"),
            "{result:?}"
        );
        assert_eq!(
            input.batches(),
            vec![
                vec![down(SHIFT)],
                vec![down(M)],
                vec![up(M)],
                vec![up(SHIFT)]
            ]
        );
    }

    #[test]
    fn send_plan_sends_each_batch_at_its_time() {
        let plan = Plan {
            ops: vec![
                emit_at(ms(0), &[down(SHIFT)]),
                emit_at(ms(40), &[down(M)]),
                emit_at(ms(40), &[up(M)]),
                emit_at(ms(100), &[up(SHIFT)]),
            ],
            on_success: vec![],
        };
        let timeline = Timeline::new();
        send_plan(&plan, &timeline, &timeline).unwrap();
        assert_eq!(
            timeline.entries(),
            vec![
                Entry::Emit(vec![down(SHIFT)]),
                Entry::Sleep(ms(40)),
                Entry::Emit(vec![down(M)]),
                Entry::Emit(vec![up(M)]),
                Entry::Sleep(ms(60)),
                Entry::Emit(vec![up(SHIFT)]),
            ]
        );
        // A panel step has no state here: it is skipped, and its time with it.
        let plan = Plan {
            ops: vec![
                emit_at(ms(0), &[down(2), up(2)]),
                TimedOp {
                    at: ms(10),
                    op: Op::Apply(next_page(), LockRule::Allows),
                },
                emit_at(ms(30), &[down(3), up(3)]),
            ],
            on_success: vec![next_page()],
        };
        let timeline = Timeline::new();
        send_plan(&plan, &timeline, &timeline).unwrap();
        assert_eq!(
            timeline.entries(),
            vec![
                Entry::Emit(vec![down(2), up(2)]),
                Entry::Sleep(ms(30)),
                Entry::Emit(vec![down(3), up(3)]),
            ]
        );
    }

    #[test]
    fn send_plan_releases_what_is_down_when_a_send_fails() {
        let plan = compiled(
            &sequence(vec![held_step(chord(&[SHIFT], M), ms(800))]),
            &on_page(0),
        )
        .unwrap();
        // The third batch, M up, fails: M and shift are still down, so both go up, M first.
        let input = FailingInputSender::failing_at(3);
        let result = send_plan(&plan, &input, &FakeClock::new());
        assert_eq!(
            input.batches(),
            vec![vec![down(SHIFT)], vec![down(M)], vec![up(M), up(SHIFT)]]
        );
        assert!(
            matches!(&result, Err(e) if e.to_string() == "emit 3 failed"),
            "{result:?}"
        );
        // The first batch fails: nothing is down, nothing more goes out.
        let input = FailingInputSender::failing_at(1);
        assert!(send_plan(&plan, &input, &FakeClock::new()).is_err());
        assert_eq!(input.batches(), Vec::<Vec<KeyEvent>>::new());
    }

    #[test]
    fn a_stopped_plan_lets_go_and_sends_nothing_more() {
        let plan = compiled(
            &sequence(vec![held_step(chord(&[SHIFT], M), ms(800)), tap_step(M)]),
            &on_page(0),
        )
        .unwrap();
        // Stopped in the wait while M is held: M and shift go up, M first,
        // in one batch, and the rest of the plan is not sent.
        let input = FakeInputSender::new();
        let mut waits = Vec::new();
        let sent = send_plan_until(&plan, &input, |wait| {
            waits.push(wait);
            waits.len() < 2
        });
        assert_eq!(sent.unwrap(), Sent::Stopped);
        assert_eq!(waits, vec![ms(40), ms(800)]);
        assert_eq!(
            input.batches(),
            vec![vec![down(SHIFT)], vec![down(M)], vec![up(M), up(SHIFT)]]
        );
        // Never stopped, it is sent whole, as `send_plan` sends it.
        let input = FakeInputSender::new();
        let sent = send_plan_until(&plan, &input, |_| true);
        assert_eq!(sent.unwrap(), Sent::Done);
        let whole = FakeInputSender::new();
        send_plan(&plan, &whole, &FakeClock::new()).unwrap();
        assert_eq!(input.batches(), whole.batches());
    }

    // --- Game and panel steps ---

    fn game_step(id: &str) -> Step {
        Step::Game(GameAction(ActionId::new(id)))
    }

    /// What a press of `action` from `state` sends: it compiles, and runs
    /// only if it compiled, as `press` does.
    fn pressed(action: &Action, state: &RuntimeState) -> (Result<Outcome, AppError>, Vec<Entry>) {
        let timeline = Timeline::new();
        let result = compiled(action, state).and_then(|plan| {
            run_plan(&plan, &mut state.clone(), &template(), &timeline, &timeline)
        });
        (result, timeline.entries())
    }

    #[test]
    fn a_sequence_with_an_unbound_game_step_sends_nothing() {
        let action = sequence(vec![tap_step(M), game_step("v_unbound")]);
        let (result, entries) = pressed(&action, &on_page(0));
        assert!(
            matches!(
                &result,
                Err(AppError::Domain(DomainError::ActionNotBound(id))) if id.as_str() == "v_unbound"
            ),
            "{result:?}"
        );
        assert_eq!(entries, vec![]);
    }

    #[test]
    fn a_refused_panel_step_sends_nothing() {
        // `p1` is the last page: there is no next one.
        let action = sequence(vec![tap_step(M), Step::App(next_page())]);
        let (result, entries) = pressed(&action, &on_page(1));
        assert!(
            matches!(result, Err(AppError::Refused(Refusal::Edge))),
            "{result:?}"
        );
        assert_eq!(entries, vec![]);
    }

    #[test]
    fn panel_steps_are_tried_in_order_on_one_state() {
        let previous_page = || Step::App(AppAction::Navigate(NavIntent::PrevPage));
        // From the last page there is no next one until the first step goes back.
        let back_and_forth = sequence(vec![previous_page(), Step::App(next_page())]);
        let result = compiled(&back_and_forth, &on_page(1));
        assert!(result.is_ok(), "{result:?}");
        // Each next page is fine from the first page, but not one after the other.
        let twice = sequence(vec![Step::App(next_page()), Step::App(next_page())]);
        let result = compiled(&twice, &on_page(0));
        assert!(
            matches!(result, Err(AppError::Refused(Refusal::Edge))),
            "{result:?}"
        );
    }

    #[test]
    fn a_sequence_mixes_keys_game_and_panel_steps() {
        let action = sequence(vec![
            tap_step(M),
            game_step("v_map"),
            Step::App(next_page()),
        ]);
        let plan = compiled(&action, &on_page(0)).unwrap();
        assert_eq!(
            plan.ops,
            vec![
                emit_at(ms(0), &[down(M), up(M)]),
                emit_at(ms(30), &[down(M), up(M)]),
                TimedOp {
                    at: ms(30),
                    op: Op::Apply(next_page(), LockRule::Blocks),
                },
            ]
        );
        let (result, _) = pressed(&action, &on_page(0));
        assert_eq!(result.unwrap().transition, NavTransition::Next);
    }

    #[test]
    fn a_panel_step_does_not_reset_the_gap() {
        let action = sequence(vec![tap_step(M), Step::App(next_page()), tap_step(B)]);
        assert_eq!(
            compiled(&action, &on_page(0)).unwrap().ops,
            vec![
                emit_at(ms(0), &[down(M), up(M)]),
                TimedOp {
                    at: ms(0),
                    op: Op::Apply(next_page(), LockRule::Blocks),
                },
                emit_at(ms(30), &[down(B), up(B)]),
            ]
        );
    }

    #[test]
    fn a_game_step_that_makes_the_press_too_slow_is_refused() {
        // Loaded, it looks like 30 ms: a game step counts as a tap. Its real
        // binding holds Q 3000 ms, after M and a gap.
        let action = sequence(vec![tap_step(M), game_step("v_slow")]);
        let (result, entries) = pressed(&action, &on_page(0));
        assert!(
            matches!(
                result,
                Err(AppError::Domain(DomainError::PressTooSlow {
                    ms: 3030,
                    max: 3000
                }))
            ),
            "{result:?}"
        );
        assert_eq!(entries, vec![]);
    }
}
