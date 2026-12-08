//! `KeyStateReader` for the platforms that cannot read the keyboard.

use plinth_application::ports::KeyStateReader;
use plinth_domain::ScanCode;

/// Answers that every key is down, so a `hold` never goes off by itself:
/// only a gesture, the lock, another template or the end of Plinth let it
/// go. The reader of every platform but Windows.
#[derive(Debug, Clone, Copy, Default)]
pub struct NullKeyState;

impl KeyStateReader for NullKeyState {
    fn is_down(&self, _key: ScanCode) -> bool {
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_key_reads_down() {
        for code in [1, 17, 42, 88, 103] {
            assert!(NullKeyState.is_down(ScanCode(code)), "{code}");
        }
    }
}
