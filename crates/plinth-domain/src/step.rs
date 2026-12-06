//! A button's `steps`: keys and waits one after the other, as one press.
//!
//! Each step does exactly one thing. A sequence is bounded: at most
//! `limits::MAX_SEQUENCE_STEPS` steps, each wait and hold within
//! `limits::MAX_STEP_MS`, and the template refuses one that would take more
//! than `limits::MAX_PLAN` (see `TemplateBuilder::build`).

use std::time::Duration;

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
}

impl Step {
    /// The binding a `Keys` step sends: its chords tapped as a template's
    /// `keys:`, or its one chord held for `hold`. `None` for a wait.
    pub fn binding(&self) -> Option<KeyBinding> {
        match self {
            Step::Keys { keys, hold } if hold.is_zero() => Some(KeyBinding::from_macro(keys)),
            Step::Keys { keys, hold } => Some(
                KeyBinding::new(vec![Stroke::held(keys.steps()[0].clone(), *hold)])
                    .expect("one stroke is a binding"),
            ),
            Step::Wait(_) => None,
        }
    }
}

/// 1 to `limits::MAX_SEQUENCE_STEPS` steps, not ending with a wait, each
/// wait and hold within `limits::MAX_STEP_MS`, and a hold only of a single
/// chord.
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
                        return Err(InvalidCode::HoldNeedsOneChord);
                    }
                    within("hold_ms", *hold)?;
                }
                Step::Wait(wait) => within("wait_ms", *wait)?,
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

    /// How long the sequence takes at least: its keys, holds and modifier
    /// settles (`KeyBinding::duration`), `limits::MACRO_STROKE_GAP` between
    /// two key steps in a row, and its waits, which take the place of the
    /// gap.
    pub fn min_duration(&self) -> Duration {
        let mut end = Duration::ZERO;
        let mut keys_before = false;
        for step in &self.0 {
            match step {
                Step::Keys { .. } => {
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
            }
        }
        end
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::action::Action;
    use crate::key::{KeyChord, ScanCode};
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
            Err(InvalidCode::HoldNeedsOneChord)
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
}
