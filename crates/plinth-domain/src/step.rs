//! A button's `steps`: keys, game actions, panel actions and waits one after
//! the other, as one press.
//!
//! Each step does exactly one thing. A sequence is bounded: at most
//! `limits::MAX_SEQUENCE_STEPS` steps, each wait and hold within
//! `limits::MAX_STEP_MS`, and the template refuses one that would take more
//! than `limits::MAX_PLAN` (see `TemplateBuilder::build`).

use std::time::Duration;

use crate::action::{AppAction, GameAction};
use crate::error::InvalidCode;
use crate::key::{limits, KeyBinding, KeyMacro, Stroke};

/// One step of a sequence: it does exactly one thing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Step {
    /// Literal keys: a single chord held for `hold` (zero is a tap), or a
    /// list of chords tapped `limits::MACRO_STROKE_GAP` apart.
    Keys { keys: KeyMacro, hold: Duration },
    /// A pause before the next step.
    Wait(Duration),
    /// A game action, sent as the keys the game's provider gives it.
    Game(GameAction),
    /// A panel action, applied to the state; never `Quit`, `ToggleLock`,
    /// `ToggleMouseGuard` or `Launch`.
    App(AppAction),
}

impl Step {
    /// The binding a `Keys` step sends: its chords tapped as a template's
    /// `keys:`, or its one chord held for `hold`. `None` for any other step:
    /// a game step's keys come from the game's provider.
    pub fn binding(&self) -> Option<KeyBinding> {
        match self {
            Step::Keys { keys, hold } if hold.is_zero() => Some(KeyBinding::from_macro(keys)),
            Step::Keys { keys, hold } => Some(
                KeyBinding::new(vec![Stroke::held(keys.steps()[0].clone(), *hold)])
                    .expect("one stroke is a binding"),
            ),
            Step::Wait(_) | Step::Game(_) | Step::App(_) => None,
        }
    }
}

/// 1 to `limits::MAX_SEQUENCE_STEPS` steps, not ending with a wait, each
/// wait and hold within `limits::MAX_STEP_MS`, a hold only of a single
/// chord, and none of them `Quit`, `ToggleLock`, `ToggleMouseGuard` or
/// `Launch`, which can only be the whole action of a gesture. A loop's body is a `Sequence` too, so
/// none of them is in a loop either.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sequence(Vec<Step>);

impl Sequence {
    pub fn new(steps: Vec<Step>) -> Result<Self, InvalidCode> {
        if steps.is_empty() {
            return Err(InvalidCode::EmptyKeySequence);
        }
        if steps.len() > limits::MAX_SEQUENCE_STEPS {
            return Err(InvalidCode::SequenceTooLong {
                len: steps.len(),
                max: limits::MAX_SEQUENCE_STEPS,
            });
        }
        let within = |field: &'static str, d: Duration| {
            if d.is_zero() || d > limits::MAX_STEP_MS {
                Err(InvalidCode::StepOutOfRange {
                    field,
                    ms: u64::try_from(d.as_millis()).unwrap_or(u64::MAX),
                })
            } else {
                Ok(())
            }
        };
        for step in &steps {
            match step {
                Step::Keys { hold, .. } if hold.is_zero() => {}
                Step::Keys { keys, hold } => {
                    if keys.steps().len() > 1 {
                        return Err(InvalidCode::HoldNeedsOneChord { field: "hold_ms" });
                    }
                    within("hold_ms", *hold)?;
                }
                Step::Wait(wait) => within("wait_ms", *wait)?,
                Step::App(AppAction::Quit) => {
                    return Err(InvalidCode::NotAllowedInSteps { action: "app.quit" })
                }
                Step::App(AppAction::ToggleLock) => {
                    return Err(InvalidCode::NotAllowedInSteps {
                        action: "app.toggle_lock",
                    })
                }
                Step::App(AppAction::ToggleMouseGuard) => {
                    return Err(InvalidCode::NotAllowedInSteps {
                        action: "app.toggle_mouse_guard",
                    })
                }
                Step::App(AppAction::Launch(_)) => {
                    return Err(InvalidCode::NotAllowedInSteps {
                        action: "app.launch",
                    })
                }
                Step::Game(_) | Step::App(_) => {}
            }
        }
        if matches!(steps.last(), Some(Step::Wait(_))) {
            return Err(InvalidCode::SequenceEndsWithWait);
        }
        Ok(Self(steps))
    }

    pub fn steps(&self) -> &[Step] {
        &self.0
    }

    /// The panel actions of its steps, in order.
    pub fn apps(&self) -> impl Iterator<Item = &AppAction> + '_ {
        self.0.iter().filter_map(|step| match step {
            Step::App(app) => Some(app),
            Step::Keys { .. } | Step::Wait(_) | Step::Game(_) => None,
        })
    }

    /// How long the sequence takes at least: its keys, holds and modifier
    /// settles (`KeyBinding::duration`), `limits::MACRO_STROKE_GAP` between
    /// two steps that send keys in a row, and its waits, which take the
    /// place of the gap. A game step counts as an instant tap (its real keys
    /// are only known when it is pressed); a panel step takes no time and
    /// keeps the gap.
    pub fn min_duration(&self) -> Duration {
        let mut end = Duration::ZERO;
        let mut keys_before = false;
        for step in &self.0 {
            match step {
                Step::Keys { .. } | Step::Game(_) => {
                    if keys_before {
                        end += limits::MACRO_STROKE_GAP;
                    }
                    end += step.binding().map_or(Duration::ZERO, |b| b.duration());
                    keys_before = true;
                }
                Step::Wait(wait) => {
                    end += *wait;
                    keys_before = false;
                }
                Step::App(_) => {}
            }
        }
        end
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::action::{Action, ActionId};
    use crate::key::{KeyChord, ScanCode};
    use crate::nav::NavIntent;
    use crate::runtime::LockRule;

    fn ms(ms: u64) -> Duration {
        Duration::from_millis(ms)
    }

    // The codes of `key_names.rs`.
    const SHIFT: u16 = 42;
    const M: u16 = 50;
    const C: u16 = 46;
    const B: u16 = 48;

    fn keys(chords: Vec<KeyChord>, hold: Duration) -> Step {
        Step::Keys {
            keys: KeyMacro::new(chords).unwrap(),
            hold,
        }
    }

    fn tap(code: u16) -> Step {
        keys(vec![KeyChord::single(ScanCode(code))], Duration::ZERO)
    }

    fn shift_m(hold: Duration) -> Step {
        keys(
            vec![KeyChord::new(vec![ScanCode(SHIFT)], ScanCode(M)).unwrap()],
            hold,
        )
    }

    #[test]
    fn a_sequence_holds_one_to_sixteen_steps() {
        assert_eq!(Sequence::new(vec![]), Err(InvalidCode::EmptyKeySequence));
        assert!(Sequence::new(vec![tap(M); 16]).is_ok());
        assert_eq!(
            Sequence::new(vec![tap(M); 17]),
            Err(InvalidCode::SequenceTooLong { len: 17, max: 16 })
        );
    }

    #[test]
    fn a_sequence_cannot_end_with_a_wait() {
        assert_eq!(
            Sequence::new(vec![tap(M), Step::Wait(ms(100))]),
            Err(InvalidCode::SequenceEndsWithWait)
        );
        assert_eq!(
            Sequence::new(vec![Step::Wait(ms(100))]),
            Err(InvalidCode::SequenceEndsWithWait)
        );
        assert!(Sequence::new(vec![Step::Wait(ms(100)), tap(M)]).is_ok());
    }

    #[test]
    fn the_duration_of_a_sequence_counts_holds_gaps_and_waits() {
        let sequence = Sequence::new(vec![shift_m(ms(800)), Step::Wait(ms(200)), tap(M)]).unwrap();
        // 40 + 800 + 40 for the held chord, then the wait; the tap takes none.
        assert_eq!(sequence.min_duration(), ms(1080));
        // Two key steps in a row are a gap apart.
        let two = Sequence::new(vec![
            tap(M),
            keys(vec![KeyChord::single(ScanCode(C))], ms(100)),
        ])
        .unwrap();
        assert_eq!(two.min_duration(), ms(130));
    }

    #[test]
    fn waits_and_holds_stay_within_three_seconds() {
        let wait = |d: Duration| Sequence::new(vec![Step::Wait(d), tap(M)]);
        assert_eq!(
            wait(Duration::ZERO),
            Err(InvalidCode::StepOutOfRange {
                field: "wait_ms",
                ms: 0
            })
        );
        assert_eq!(
            wait(ms(3001)),
            Err(InvalidCode::StepOutOfRange {
                field: "wait_ms",
                ms: 3001
            })
        );
        assert!(wait(ms(3000)).is_ok());
        assert!(wait(ms(1)).is_ok());

        let hold = |d: Duration| Sequence::new(vec![shift_m(d)]);
        assert_eq!(
            hold(ms(3001)),
            Err(InvalidCode::StepOutOfRange {
                field: "hold_ms",
                ms: 3001
            })
        );
        assert!(hold(ms(3000)).is_ok());
        // A hold of zero is a tap.
        assert!(hold(Duration::ZERO).is_ok());
    }

    #[test]
    fn a_hold_needs_one_chord() {
        let list = || vec![KeyChord::single(ScanCode(C)), KeyChord::single(ScanCode(B))];
        assert_eq!(
            Sequence::new(vec![keys(list(), ms(100))]),
            Err(InvalidCode::HoldNeedsOneChord { field: "hold_ms" })
        );
        // Tapped, a list is fine.
        assert!(Sequence::new(vec![keys(list(), Duration::ZERO)]).is_ok());
    }

    #[test]
    fn the_limits_of_a_press_are_three_seconds() {
        assert_eq!(limits::MAX_SEQUENCE_STEPS, 16);
        assert_eq!(limits::MAX_STEP_MS, ms(3000));
        assert_eq!(limits::MAX_PLAN, ms(3000));
    }

    #[test]
    fn a_sequence_of_keys_works_while_locked() {
        let sequence = Sequence::new(vec![tap(M), Step::Wait(ms(100)), tap(C)]).unwrap();
        assert_eq!(
            LockRule::default_for(&Action::Sequence(sequence)),
            LockRule::Allows
        );
    }

    #[test]
    fn quit_and_the_lock_cannot_be_steps() {
        for (app, action) in [
            (AppAction::Quit, "app.quit"),
            (AppAction::ToggleLock, "app.toggle_lock"),
            (AppAction::ToggleMouseGuard, "app.toggle_mouse_guard"),
        ] {
            assert_eq!(
                Sequence::new(vec![tap(M), Step::App(app)]),
                Err(InvalidCode::NotAllowedInSteps { action })
            );
        }
        // Any other panel action is a step.
        for app in [
            AppAction::SwitchSidebarSide,
            AppAction::Navigate(NavIntent::Home),
        ] {
            assert!(Sequence::new(vec![tap(M), Step::App(app)]).is_ok());
        }
    }

    fn launch() -> AppAction {
        AppAction::Launch(crate::action::LauncherName::new("notes").unwrap())
    }

    #[test]
    fn a_launch_cannot_be_a_step() {
        assert_eq!(
            Sequence::new(vec![tap(M), Step::App(launch())]),
            Err(InvalidCode::NotAllowedInSteps {
                action: "app.launch"
            })
        );
        assert_eq!(
            Sequence::new(vec![Step::App(launch())]),
            Err(InvalidCode::NotAllowedInSteps {
                action: "app.launch"
            })
        );
    }

    #[test]
    fn a_launch_cannot_be_in_a_loop() {
        // A loop's body is a sequence: the launch is refused as a step,
        // before the loop's own check of its panel steps.
        let body = Sequence::new(vec![tap(M), Step::Wait(ms(100)), Step::App(launch())]);
        let looped = body.map(|body| crate::action::LoopAction {
            body,
            every: ms(500),
        });
        assert_eq!(
            looped,
            Err(InvalidCode::NotAllowedInSteps {
                action: "app.launch"
            })
        );
    }

    #[test]
    fn a_sequence_that_navigates_is_blocked_by_the_lock_by_default() {
        let rule = |last: Step| {
            LockRule::default_for(&Action::Sequence(
                Sequence::new(vec![tap(M), last, tap(C)]).unwrap(),
            ))
        };
        assert_eq!(
            rule(Step::App(AppAction::Navigate(NavIntent::NextPage))),
            LockRule::Blocks
        );
        assert_eq!(
            rule(Step::App(AppAction::SwitchSidebarSide)),
            LockRule::Allows
        );
        assert_eq!(
            rule(Step::Game(GameAction(ActionId::new("v_map")))),
            LockRule::Allows
        );
    }

    #[test]
    fn a_game_step_counts_as_a_tap() {
        let game = || Step::Game(GameAction(ActionId::new("v_map")));
        // A gap after the key step and another after the game step; a panel
        // step takes no time and keeps the gap.
        let sequence = Sequence::new(vec![
            tap(M),
            game(),
            Step::App(AppAction::SwitchSidebarSide),
            tap(C),
        ])
        .unwrap();
        assert_eq!(sequence.min_duration(), ms(60));
    }
}
