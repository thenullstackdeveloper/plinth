//! Value objects related to keys and bindings.
//!
//! The domain reasons in terms of **physical scancodes** (the key in the
//! top-left row, not the letter it produces): the compositor applies the layout
//! on top. Games usually bind by physical key, so this fits (see
//! `docs/input-linux.md`). Here we only store the code number; translating each
//! game's token → `ScanCode` is the infrastructure layer's job, not the
//! domain's.

use std::time::Duration;

use crate::error::{InvalidCode, TemplateInvalid};
use crate::image::ImageRef;

/// The bounds and timings of a key binding, one table for every source; the 1.0 values.
pub mod limits {
    /// Most strokes a binding holds, a template's `keys:` list too.
    pub const MAX_STROKES: usize = 16;
    /// The pause between two strokes of a template's `keys:`, so the game reads each one.
    pub const MACRO_STROKE_GAP: std::time::Duration = std::time::Duration::from_millis(30);
    /// How long a chord's modifiers are down before its key, how long the key of a
    /// tapped chord is down, and how long the modifiers stay down after it, so a game
    /// that reads the keyboard once per frame sees them.
    pub const MODIFIER_SETTLE: std::time::Duration = std::time::Duration::from_millis(40);
    /// Most steps a button's `steps:` holds.
    pub const MAX_SEQUENCE_STEPS: usize = 16;
    /// The longest a step may wait (`wait_ms`) or hold its key (`hold_ms`).
    pub const MAX_STEP_MS: std::time::Duration = std::time::Duration::from_millis(3000);
    /// The longest a press may take, from its first key to its last.
    pub const MAX_PLAN: std::time::Duration = std::time::Duration::from_millis(3000);
}

/// A physical scancode (e.g. the "A" key == 30). An opaque newtype: the domain
/// does not interpret the value, it only carries it to the input layer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ScanCode(pub u16);

impl ScanCode {
    pub const fn new(code: u16) -> Self {
        Self(code)
    }

    pub const fn get(self) -> u16 {
        self.0
    }
}

/// A literal key with the modifiers held around it (`shift+1`): one step of a
/// [`KeyMacro`]. The domain does not know which codes are modifiers; it only
/// guarantees that no code appears twice.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeyChord {
    modifiers: Vec<ScanCode>,
    key: ScanCode,
}

impl KeyChord {
    /// Builds a chord. A modifier repeated, or equal to the key, is rejected.
    pub fn new(modifiers: Vec<ScanCode>, key: ScanCode) -> Result<Self, TemplateInvalid> {
        let mut seen = std::collections::HashSet::new();
        for code in modifiers.iter().chain(std::iter::once(&key)) {
            if !seen.insert(*code) {
                return Err(InvalidCode::InvalidChord { code: code.get() }.into());
            }
        }
        Ok(Self { modifiers, key })
    }

    /// A bare key, without modifiers.
    pub fn single(key: ScanCode) -> Self {
        Self {
            modifiers: Vec::new(),
            key,
        }
    }

    /// The modifiers, in the order they are pressed.
    pub fn modifiers(&self) -> &[ScanCode] {
        &self.modifiers
    }

    pub fn key(&self) -> ScanCode {
        self.key
    }
}

/// The literal keys a template binds to a button: a non-empty, bounded list
/// of chords fired one after the other on a single tap. It never resolves
/// through a game provider, and it holds nothing but key codes. It is the
/// form a 1.0 template writes; [`KeyBinding::from_macro`] turns it into the
/// binding a press sends.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeyMacro(Vec<KeyChord>);

impl KeyMacro {
    /// The longest macro a single tap may fire: [`limits::MAX_STROKES`].
    pub const MAX_STEPS: usize = limits::MAX_STROKES;

    pub fn new(steps: Vec<KeyChord>) -> Result<Self, TemplateInvalid> {
        if steps.is_empty() {
            return Err(InvalidCode::EmptyKeySequence.into());
        }
        if steps.len() > Self::MAX_STEPS {
            return Err(InvalidCode::MacroTooLong {
                len: steps.len(),
                max: Self::MAX_STEPS,
            }
            .into());
        }
        Ok(Self(steps))
    }

    pub fn steps(&self) -> &[KeyChord] {
        &self.0
    }
}

/// One key gesture: a chord pressed, held for `hold`, then released.
/// A `hold` of zero is a tap.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Stroke {
    chord: KeyChord,
    hold: Duration,
}

impl Stroke {
    /// The chord pressed and released at once.
    pub fn tap(chord: KeyChord) -> Self {
        Self {
            chord,
            hold: Duration::ZERO,
        }
    }

    /// The chord pressed, held for `hold`, then released.
    pub fn held(chord: KeyChord, hold: Duration) -> Self {
        Self { chord, hold }
    }

    pub fn chord(&self) -> &KeyChord {
        &self.chord
    }

    pub fn hold(&self) -> Duration {
        self.hold
    }
}

/// What a key is bound to: strokes in order, with `gap` before every stroke
/// but the first. Game providers and a template's `keys:` both give one, so a
/// single runner turns any of them into batches and waits.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeyBinding {
    strokes: Vec<Stroke>,
    gap: Duration,
}

impl KeyBinding {
    /// 1 to `limits::MAX_STROKES` strokes, none between them: what a game's
    /// keybinds give.
    pub fn new(strokes: Vec<Stroke>) -> Result<Self, TemplateInvalid> {
        if strokes.is_empty() {
            return Err(InvalidCode::EmptyKeySequence.into());
        }
        if strokes.len() > limits::MAX_STROKES {
            return Err(InvalidCode::MacroTooLong {
                len: strokes.len(),
                max: limits::MAX_STROKES,
            }
            .into());
        }
        Ok(Self {
            strokes,
            gap: Duration::ZERO,
        })
    }

    /// One tap of one key.
    pub fn single_press(code: ScanCode) -> Self {
        Self {
            strokes: vec![Stroke::tap(KeyChord::single(code))],
            gap: Duration::ZERO,
        }
    }

    /// A template's `keys:`: each chord a tap, `limits::MACRO_STROKE_GAP` apart.
    pub fn from_macro(keys: &KeyMacro) -> Self {
        Self {
            strokes: keys.steps().iter().cloned().map(Stroke::tap).collect(),
            gap: limits::MACRO_STROKE_GAP,
        }
    }

    pub fn strokes(&self) -> &[Stroke] {
        &self.strokes
    }

    pub fn gap(&self) -> Duration {
        self.gap
    }

    /// Where the binding ends when it starts at 0: the time its last key
    /// comes up. A bare key's tap takes no time and its hold takes `hold`; a
    /// chord with modifiers takes `limits::MODIFIER_SETTLE` before its key,
    /// its `hold` (or `MODIFIER_SETTLE` for a tap) and `MODIFIER_SETTLE`
    /// after it; and every stroke but the first starts `gap` after the one
    /// before ends. The rule the press follows, so the two always agree.
    pub fn duration(&self) -> Duration {
        let settle = limits::MODIFIER_SETTLE;
        let mut end = Duration::ZERO;
        for (i, stroke) in self.strokes.iter().enumerate() {
            if i > 0 {
                end += self.gap;
            }
            end += if stroke.chord().modifiers().is_empty() {
                stroke.hold()
            } else if stroke.hold().is_zero() {
                settle + settle + settle
            } else {
                settle + stroke.hold() + settle
            };
        }
        end
    }
}

/// The side the sidebar lives on. For right-/left-handed use.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SidebarSide {
    Left,
    Right,
}

impl SidebarSide {
    pub fn flip(self) -> Self {
        match self {
            SidebarSide::Left => SidebarSide::Right,
            SidebarSide::Right => SidebarSide::Left,
        }
    }
}

/// The template format a template was written for. While the format is in
/// development there is only one: format 1, written `"1"` or `"1.0"`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SchemaVersion;

impl SchemaVersion {
    /// Format 1.0, the only version while the format is in development.
    pub const V1_0: SchemaVersion = SchemaVersion;

    /// `1` or `1.0`; anything else is an unsupported format.
    pub fn parse(raw: &str) -> Result<Self, TemplateInvalid> {
        match raw {
            "1" | "1.0" => Ok(Self::V1_0),
            _ => Err(InvalidCode::UnsupportedFormat(raw.to_string()).into()),
        }
    }
}

/// Position of a component within its page (logical grid): its first cell,
/// and how many rows and columns it covers from there (1 for a button of one
/// cell). In the sidebar both spans are 1.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ComponentPosition {
    pub row: u16,
    pub col: u16,
    pub row_span: u16,
    pub col_span: u16,
}

/// Purely visual properties of a component (label, icon, image…). The domain
/// does not interpret them; it carries them to the UI via the DTO. Where each
/// one may be used is a rule of `Template`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VisualProps {
    pub label: Option<String>,
    /// A second, smaller line under the label, `{value}` and all. Never the
    /// button's name: the UI gives it as its description.
    pub sublabel: Option<String>,
    /// A small image next to the label, or alone with `hide_label`.
    pub icon: Option<ImageRef>,
    /// An image that fills the face of the button.
    pub image: Option<ImageRef>,
    /// The label is hidden from view but stays the button's accessible name.
    pub hide_label: bool,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn version_1_and_1_0_are_the_same() {
        assert_eq!(SchemaVersion::parse("1"), SchemaVersion::parse("1.0"));
        assert_eq!(SchemaVersion::parse("1"), Ok(SchemaVersion::V1_0));
    }

    #[test]
    fn only_1_and_1_0_are_accepted() {
        for raw in [
            "1.1", "1.9999", "1.01", "1.00", "1.12345", "1.", "1.0.0", "01", "1.a",
        ] {
            assert_eq!(
                SchemaVersion::parse(raw),
                Err(InvalidCode::UnsupportedFormat(raw.to_string()).into()),
                "{raw}"
            );
        }
        for raw in ["1", "1.0"] {
            assert_eq!(SchemaVersion::parse(raw), Ok(SchemaVersion::V1_0), "{raw}");
        }
    }
}
