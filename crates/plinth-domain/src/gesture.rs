//! The gestures a button answers, and how long they take.
//!
//! Every button fires on a tap; a button may also fire another action on a
//! long press. Each gesture is a human gesture on the panel: nothing here
//! fires on its own.

use std::fmt;
use std::time::Duration;

/// A human gesture on a button.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Gesture {
    /// A press that lifts before it becomes a long press.
    Tap,
    /// A press held on the button until `GestureTimes::long_press`.
    LongPress,
    /// Two taps within `GestureTimes::double_tap`.
    DoubleTap,
}

impl Gesture {
    /// Every gesture, the tap first.
    pub const ALL: [Gesture; 3] = [Gesture::Tap, Gesture::LongPress, Gesture::DoubleTap];
}

/// The gesture as a template writes it: `tap`, `long_press` or `double_tap`.
impl fmt::Display for Gesture {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Gesture::Tap => "tap",
            Gesture::LongPress => "long_press",
            Gesture::DoubleTap => "double_tap",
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
    /// How long a press is held before it is a long press.
    pub fn long_press(&self) -> Duration {
        self.long_press
    }

    /// How soon after a tap a second one makes a double tap.
    pub fn double_tap(&self) -> Duration {
        self.double_tap
    }
}

/// A long press at 500 ms, and a second tap within 300 ms.
impl Default for GestureTimes {
    fn default() -> Self {
        Self {
            long_press: Duration::from_millis(500),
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
    fn the_default_times_are_500_and_300_ms() {
        let times = GestureTimes::default();
        assert_eq!(times.long_press(), Duration::from_millis(500));
        assert_eq!(times.double_tap(), Duration::from_millis(300));
    }
}
