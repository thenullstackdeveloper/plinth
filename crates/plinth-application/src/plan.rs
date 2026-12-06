//! A press as data. `compile` turns an action into a `Plan`: every batch of
//! keys and every app action, each at its time from the start of the press.
//! It needs no clock and changes nothing, so a press that cannot go through
//! (a game action with no key, an app action the state refuses) fails here,
//! before anything is sent. `run_plan` then carries the plan out.

use std::time::Duration;

use plinth_domain::{
    limits, Action, AppAction, DomainError, GameAction, KeyBinding, LockRule, NavTransition,
    RuntimeState, Template,
};

use crate::ports::{Clock, GameKeybindProvider, InputSender, KeyEvent, ResolveError};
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
///
/// `rule` does not stop keys here: `press` checks it before it compiles.
///
/// No plan mixes the two kinds: an app step never reaches the input layer
/// and a key step never touches the state.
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
        Action::Game(game) => binding_ops(&resolve_binding(provider, game)?),
        Action::Keys(keys) => binding_ops(&KeyBinding::from_macro(keys)),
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

/// The batches of a binding, each at its time. The first stroke starts at 0
/// and each next one `gap` after the end of the one before.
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
fn binding_ops(binding: &KeyBinding) -> Vec<TimedOp> {
    let mut ops = Vec::new();
    let mut start = Duration::ZERO;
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
    ops
}

/// Carries `plan` out: the operations in order, each after a wait of the
/// difference between its `at` and the one before (a wait of zero is never
/// asked of the clock); an `Emit` goes to `input` and an `Apply` to
/// `state.apply` with its rule. Then `on_success`, in order and with
/// `LockRule::Blocks`, only if every operation went through: the first error
/// stops the plan before it. A refusal in `on_success` is returned, and what
/// was sent stays sent.
///
/// The outcome's transition is the last applied one, so the navigation of
/// `on_success` sets it (`None` if nothing moved), and `quit` says whether a
/// `Quit` was applied, which `on_success` never holds.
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
    };
    let mut apply =
        |app: &AppAction, rule: LockRule, state: &mut RuntimeState| -> Result<(), AppError> {
            outcome.transition = state.apply(app, template, rule)?;
            outcome.quit |= *app == AppAction::Quit;
            Ok(())
        };
    let mut prev = Duration::ZERO;
    for timed in &plan.ops {
        if timed.at > prev {
            clock.sleep(timed.at - prev);
        }
        prev = timed.at;
        match &timed.op {
            Op::Emit(events) => input.emit(events)?,
            Op::Apply(app, rule) => apply(app, *rule, state)?,
        }
    }
    for app in &plan.on_success {
        apply(app, LockRule::Blocks, state)?;
    }
    Ok(outcome)
}

#[cfg(all(test, feature = "testing"))]
mod tests {
    use super::*;
    use crate::testing::{Entry, FakeKeybindProvider, Timeline};
    use plinth_domain::testing::{ComponentBuilder, TemplateFixture};
    use plinth_domain::{
        ActionCatalog, ActionId, KeyChord, KeyMacro, NavIntent, PageId, Refusal, ScanCode,
        SidebarSide, Stroke,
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

    /// `v_bound` holds shift for 80 ms, then taps T; `v_unbound` has no key.
    fn provider() -> FakeKeybindProvider {
        FakeKeybindProvider::new(
            vec![(
                GameAction(ActionId::new("v_bound")),
                KeyBinding::new(vec![
                    Stroke::held(KeyChord::single(ScanCode(42)), ms(80)),
                    Stroke::tap(KeyChord::single(ScanCode(20))),
                ])
                .unwrap(),
            )],
            ActionCatalog::from_actions([ActionId::new("v_bound"), ActionId::new("v_unbound")]),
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
        binding_ops(&KeyBinding::from_macro(&KeyMacro::new(steps).unwrap()))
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
            binding_ops(&binding),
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
}
