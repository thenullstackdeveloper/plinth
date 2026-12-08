//! The gestures a button answers, and how long they take.
//!
//! Every button fires on a tap; a button may also fire another action on a
//! long press. Each gesture is a human gesture on the panel: nothing here
//! fires on its own.

use std::fmt;
use std::ops::RangeInclusive;
use std::time::Duration;

use crate::error::InvalidCode;

/// The `long_press_ms` a template may write, in milliseconds.
pub const LONG_PRESS_MS: RangeInclusive<u64> = 300..=1500;

/// The `double_tap_ms` a template may write, in milliseconds.
pub const DOUBLE_TAP_MS: RangeInclusive<u64> = 150..=500;

/// A human gesture on a button.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Gesture {
    /// A press that lifts before it becomes a long press.
    Tap,
    /// A press held on the button until `GestureTimes::long_press`.
    LongPress,
    /// Two taps within `GestureTimes::double_tap`.
    DoubleTap,
    /// The pointer went down on a button whose tap is a `repeat`, which
    /// starts sending its keys; the UI says it, and a template never writes
    /// it. Not in [`Gesture::ALL`]: a button has no action of its own for
    /// it ([`crate::template::Component::action_for`]).
    Down,
}

impl Gesture {
    /// Every gesture a template writes, the tap first: never
    /// [`Gesture::Down`].
    pub const ALL: [Gesture; 3] = [Gesture::Tap, Gesture::LongPress, Gesture::DoubleTap];
}

/// The gesture as a template writes it: `tap`, `long_press` or `double_tap`;
/// `down`, which no template writes, for [`Gesture::Down`].
impl fmt::Display for Gesture {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Gesture::Tap => "tap",
            Gesture::LongPress => "long_press",
            Gesture::DoubleTap => "double_tap",
            Gesture::Down => "down",
        })
    }
}

/// How long a press is held before it is a long press, and how soon a
/// second tap has to come to make a double tap.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GestureTimes {
    long_press: Duration,
    double_tap: Duration,
}

impl GestureTimes {
    /// The times a template writes, in milliseconds: `long_press_ms` within
    /// `LONG_PRESS_MS` and `double_tap_ms` within `DOUBLE_TAP_MS`, checked
    /// in that order.
    pub fn new(long_press_ms: u64, double_tap_ms: u64) -> Result<Self, InvalidCode> {
        in_range("long_press_ms", long_press_ms, &LONG_PRESS_MS)?;
        in_range("double_tap_ms", double_tap_ms, &DOUBLE_TAP_MS)?;
        Ok(Self {
            long_press: Duration::from_millis(long_press_ms),
            double_tap: Duration::from_millis(double_tap_ms),
        })
    }

    /// How long a press is held before it is a long press.
    pub fn long_press(&self) -> Duration {
        self.long_press
    }

    /// How soon after a tap a second one makes a double tap.
    pub fn double_tap(&self) -> Duration {
        self.double_tap
    }
}

/// Nothing when `range` holds `ms`, or else `GestureTimeOutOfRange` for `field`.
fn in_range(field: &'static str, ms: u64, range: &RangeInclusive<u64>) -> Result<(), InvalidCode> {
    if range.contains(&ms) {
        Ok(())
    } else {
        Err(InvalidCode::GestureTimeOutOfRange {
            field,
            ms,
            min: *range.start(),
            max: *range.end(),
        })
    }
}

/// A long press at 400 ms, and a second tap within 300 ms.
impl Default for GestureTimes {
    fn default() -> Self {
        Self {
            long_press: Duration::from_millis(400),
            double_tap: Duration::from_millis(300),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_gesture_is_written_as_a_template_writes_it() {
        let names: Vec<String> = Gesture::ALL.iter().map(Gesture::to_string).collect();
        assert_eq!(names, vec!["tap", "long_press", "double_tap"]);
    }

    #[test]
    fn the_default_times_are_400_and_300_ms() {
        let times = GestureTimes::default();
        assert_eq!(times.long_press(), Duration::from_millis(400));
        assert_eq!(times.double_tap(), Duration::from_millis(300));
    }

    #[test]
    fn gesture_times_stay_in_range() {
        let out = |field: &'static str, ms: u64, min: u64, max: u64| {
            Err(InvalidCode::GestureTimeOutOfRange {
                field,
                ms,
                min,
                max,
            })
        };
        assert_eq!(
            GestureTimes::new(299, 300),
            out("long_press_ms", 299, 300, 1500)
        );
        assert_eq!(
            GestureTimes::new(1501, 300),
            out("long_press_ms", 1501, 300, 1500)
        );
        assert_eq!(
            GestureTimes::new(500, 149),
            out("double_tap_ms", 149, 150, 500)
        );
        assert_eq!(
            GestureTimes::new(500, 501),
            out("double_tap_ms", 501, 150, 500)
        );
        // The ends are in range.
        for (long_press, double_tap) in [(300, 150), (1500, 500), (300, 500), (1500, 150)] {
            let times = GestureTimes::new(long_press, double_tap).unwrap();
            assert_eq!(times.long_press(), Duration::from_millis(long_press));
            assert_eq!(times.double_tap(), Duration::from_millis(double_tap));
        }
        // The long press is checked first.
        assert_eq!(
            GestureTimes::new(1501, 501),
            out("long_press_ms", 1501, 300, 1500)
        );
        // Its message names the field, as the template writes it.
        assert_eq!(
            GestureTimes::new(1501, 300).unwrap_err().to_string(),
            "`gestures` has `long_press_ms: 1501`; it must be from 300 to 1500"
        );
    }
}
