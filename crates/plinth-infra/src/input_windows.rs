//! `InputSender` over the Win32 `SendInput` API.
//!
//! The Windows counterpart of `input_uinput`. `SendInput` injects events into
//! the same queue the OS uses for physical keyboards, so the focused window
//! cannot tell them apart. It is the mechanism used by Stream Deck, AutoHotkey
//! and similar tools, and it never touches the target process.
//!
//! **Scancodes:** events are sent with `KEYEVENTF_SCANCODE`, i.e. by physical
//! key position rather than by virtual key. This matches the domain's
//! `ScanCode` model and makes the result independent of the user's keyboard
//! layout, which is what games bind against.
//!
//! **Which scancode:** the domain carries evdev scancodes; `win_keys::scan_event`
//! gives the Set-1 scancode each one is sent as, and whether it is an
//! E0-prefixed key, sent with `KEYEVENTF_EXTENDEDKEY`: the arrows and the
//! navigation keys, numpad enter and divide, the right ctrl and alt, Win,
//! Print Screen, Menu and the media keys. Without that flag Windows takes it
//! for another key with the same scancode (an arrow for a numpad digit, a
//! media key for a letter). The main block (evdev codes 1-88: letters,
//! digits, F1-F12, the numpad, the locks, the modifiers but the right ctrl
//! and alt) is numerically the Set-1 scancodes and goes unchanged, without the
//! flag, and so do F13 to F24, whose scancodes are 0x64-0x6E and 0x76. A code
//! `win_keys` has no row for returns an error instead of silently sending the
//! wrong key.

use plinth_application::{InputError, InputSender, KeyEvent};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_EXTENDEDKEY, KEYEVENTF_KEYUP,
    KEYEVENTF_SCANCODE, VIRTUAL_KEY,
};

use crate::win_keys::{scan_event, ScanEvent};

/// Sends key events through the Win32 `SendInput` API.
#[derive(Default)]
pub struct WindowsInputSender;

impl WindowsInputSender {
    pub fn new() -> Self {
        Self
    }
}

fn to_input(event: &KeyEvent) -> Result<INPUT, InputError> {
    let ScanEvent { scan, extended, up } = scan_event(event)?;

    let mut flags = KEYEVENTF_SCANCODE;
    if extended {
        flags |= KEYEVENTF_EXTENDEDKEY;
    }
    if up {
        flags |= KEYEVENTF_KEYUP;
    }

    Ok(INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: VIRTUAL_KEY(0),
                wScan: scan,
                dwFlags: flags,
                time: 0,
                dwExtraInfo: 0,
            },
        },
    })
}

impl InputSender for WindowsInputSender {
    fn emit(&self, events: &[KeyEvent]) -> Result<(), InputError> {
        let inputs: Vec<INPUT> = events
            .iter()
            .map(to_input)
            .collect::<Result<Vec<_>, InputError>>()?;

        let size = std::mem::size_of::<INPUT>() as i32;
        // SAFETY: `inputs` is a valid, correctly sized slice of INPUT structs
        // and `size` is the size the API expects.
        let sent = unsafe { SendInput(&inputs, size) };

        if sent as usize != inputs.len() {
            return Err(InputError(format!(
                "SendInput delivered {sent} of {} events",
                inputs.len()
            )));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use plinth_domain::ScanCode;

    #[test]
    fn maps_a_press_to_a_scancode_event() {
        let input = to_input(&KeyEvent::down(ScanCode::new(30))).unwrap();
        // SAFETY: the union is initialised as a keyboard input by `to_input`.
        let ki = unsafe { input.Anonymous.ki };
        assert_eq!(ki.wScan, 30);
        assert_eq!(ki.dwFlags, KEYEVENTF_SCANCODE);
    }

    #[test]
    fn marks_key_up_events() {
        let input = to_input(&KeyEvent::up(ScanCode::new(30))).unwrap();
        // SAFETY: as above.
        let ki = unsafe { input.Anonymous.ki };
        assert_eq!(ki.dwFlags, KEYEVENTF_SCANCODE | KEYEVENTF_KEYUP);
    }

    #[test]
    fn marks_extended_keys() {
        // evdev KEY_UP (103) is E0 48 on Windows.
        let input = to_input(&KeyEvent::up(ScanCode::new(103))).unwrap();
        // SAFETY: as above.
        let ki = unsafe { input.Anonymous.ki };
        assert_eq!(ki.wScan, 0x48);
        assert_eq!(
            ki.dwFlags,
            KEYEVENTF_SCANCODE | KEYEVENTF_EXTENDEDKEY | KEYEVENTF_KEYUP
        );
    }

    #[test]
    fn rejects_a_code_without_a_windows_key() {
        assert!(to_input(&KeyEvent::down(ScanCode::new(200))).is_err());
    }
}
