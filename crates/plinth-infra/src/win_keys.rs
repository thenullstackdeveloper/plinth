//! How each evdev scancode a template or a game can name is sent and read on
//! Windows, as a table.
//!
//! The domain carries evdev scancodes. `SendInput` takes a Set-1 scancode
//! plus, for the keys of the extended cluster (arrows, navigation keys…), the
//! `KEYEVENTF_EXTENDEDKEY` flag that stands for their `E0` prefix; without it
//! Windows takes them for the numpad key with the same scancode.
//! `GetAsyncKeyState` takes a virtual key. This module says, for each code,
//! the scancode, the flag and the virtual key, and is plain Rust with no
//! Win32 call, so its tests run on every platform; `input_windows` and
//! `key_state_windows` only turn its answers into Win32 calls.
//!
//! Codes 1 to 88, the main block, are numerically the Set-1 scancodes: they
//! are sent unchanged, without the flag, and read through the virtual key the
//! keyboard layout in use gives them. A code without a row cannot be sent.

use plinth_application::{InputError, KeyEvent, KeyValue};
use plinth_domain::ScanCode;

/// How one key is sent and read on Windows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WinKey {
    /// The Set-1 scancode, without its `E0` prefix.
    pub scan: u16,
    /// Whether the key is `E0`-prefixed: sent with `KEYEVENTF_EXTENDEDKEY`.
    pub extended: bool,
    /// The virtual key it is read by, whatever the layout; `None` for one
    /// read by the virtual key the layout in use gives `scan`.
    pub vk: Option<u16>,
    /// The virtual key a numpad key gives with Num Lock off, if another.
    pub vk_without_numlock: Option<u16>,
}

/// How `code` is sent and read on Windows, or `None` if it cannot be.
pub fn win_key(code: ScanCode) -> Option<WinKey> {
    let code = code.get();
    if (1..=88).contains(&code) {
        return Some(WinKey {
            scan: code,
            extended: false,
            vk: None,
            vk_without_numlock: None,
        });
    }
    // The extended keys: (scan, virtual key), both fixed.
    let (scan, vk) = match code {
        102 => (0x47, 0x24), // home
        103 => (0x48, 0x26), // up
        104 => (0x49, 0x21), // pageup
        105 => (0x4B, 0x25), // left
        106 => (0x4D, 0x27), // right
        107 => (0x4F, 0x23), // end
        108 => (0x50, 0x28), // down
        109 => (0x51, 0x22), // pagedown
        110 => (0x52, 0x2D), // insert
        111 => (0x53, 0x2E), // delete
        _ => return None,
    };
    Some(WinKey {
        scan,
        extended: true,
        vk: Some(vk),
        vk_without_numlock: None,
    })
}

/// What `SendInput` is given for one key event.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScanEvent {
    /// The Set-1 scancode, without its `E0` prefix.
    pub scan: u16,
    /// Whether it goes with `KEYEVENTF_EXTENDEDKEY`.
    pub extended: bool,
    /// Whether it goes with `KEYEVENTF_KEYUP`.
    pub up: bool,
}

/// The scancode event `event` is sent as, or an error for a code without a
/// row.
pub fn scan_event(event: &KeyEvent) -> Result<ScanEvent, InputError> {
    let code = event.code.get();
    let key = win_key(event.code).ok_or_else(|| {
        InputError(format!(
            "scancode {code} is outside the pass-through range (1-88); \
             extended keys are not translated yet"
        ))
    })?;
    Ok(ScanEvent {
        scan: key.scan,
        extended: key.extended,
        up: event.value == KeyValue::Up,
    })
}

/// How a key is read with `GetAsyncKeyState`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum KeyRead {
    /// By the virtual key the layout in use gives this scancode
    /// (`MapVirtualKeyW`).
    ByLayout(u16),
    /// By these virtual keys: down while any of them is.
    Fixed(Vec<u16>),
}

/// How `code` is read, or `None` if it has no row.
pub fn key_read(code: ScanCode) -> Option<KeyRead> {
    let key = win_key(code)?;
    Some(match key.vk {
        None => KeyRead::ByLayout(key.scan),
        Some(vk) => KeyRead::Fixed(std::iter::once(vk).chain(key.vk_without_numlock).collect()),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::key_names::{scan_code, KEY_NAMES};

    /// Every key name a template could use before the navigation keys: each
    /// must still be sent and read as it was.
    const NAMES_OF_THE_MAIN_BLOCK: [&str; 67] = [
        "esc",
        "1",
        "2",
        "3",
        "4",
        "5",
        "6",
        "7",
        "8",
        "9",
        "0",
        "-",
        "=",
        "backspace",
        "tab",
        "q",
        "w",
        "e",
        "r",
        "t",
        "y",
        "u",
        "i",
        "o",
        "p",
        "[",
        "]",
        "enter",
        "ctrl",
        "a",
        "s",
        "d",
        "f",
        "g",
        "h",
        "j",
        "k",
        "l",
        ";",
        "'",
        "`",
        "shift",
        "\\",
        "z",
        "x",
        "c",
        "v",
        "b",
        "n",
        "m",
        ",",
        ".",
        "/",
        "alt",
        "space",
        "f1",
        "f2",
        "f3",
        "f4",
        "f5",
        "f6",
        "f7",
        "f8",
        "f9",
        "f10",
        "f11",
        "f12",
    ];

    fn key(code: u16) -> Option<WinKey> {
        win_key(ScanCode::new(code))
    }

    fn extended(scan: u16, vk: u16) -> Option<WinKey> {
        Some(WinKey {
            scan,
            extended: true,
            vk: Some(vk),
            vk_without_numlock: None,
        })
    }

    fn main_block(code: u16) -> Option<WinKey> {
        Some(WinKey {
            scan: code,
            extended: false,
            vk: None,
            vk_without_numlock: None,
        })
    }

    #[test]
    fn the_navigation_keys_are_extended_with_a_fixed_virtual_key() {
        assert_eq!(key(103), extended(0x48, 0x26)); // up
        assert_eq!(key(108), extended(0x50, 0x28)); // down
        assert_eq!(key(105), extended(0x4B, 0x25)); // left
        assert_eq!(key(106), extended(0x4D, 0x27)); // right
        assert_eq!(key(102), extended(0x47, 0x24)); // home
        assert_eq!(key(107), extended(0x4F, 0x23)); // end
        assert_eq!(key(104), extended(0x49, 0x21)); // pageup
        assert_eq!(key(109), extended(0x51, 0x22)); // pagedown
        assert_eq!(key(110), extended(0x52, 0x2D)); // insert
        assert_eq!(key(111), extended(0x53, 0x2E)); // delete
    }

    #[test]
    fn the_main_block_passes_through_and_is_read_by_layout() {
        assert_eq!(key(30), main_block(30)); // a
        assert_eq!(key(86), main_block(86)); // the 102nd key, unnamed
        for code in 1..=88 {
            assert_eq!(key(code), main_block(code), "{code}");
        }
    }

    #[test]
    fn a_code_without_a_row_has_no_windows_key() {
        assert_eq!(key(0), None);
        assert_eq!(key(89), None);
        assert_eq!(key(101), None);
        assert_eq!(key(112), None);
        assert_eq!(key(200), None);
    }

    #[test]
    fn scan_event_carries_the_extended_flag_and_the_direction() {
        let up = ScanCode::new(103);
        assert_eq!(
            scan_event(&KeyEvent::down(up)).unwrap(),
            ScanEvent {
                scan: 0x48,
                extended: true,
                up: false
            }
        );
        assert_eq!(
            scan_event(&KeyEvent::up(up)).unwrap(),
            ScanEvent {
                scan: 0x48,
                extended: true,
                up: true
            }
        );
    }

    #[test]
    fn scan_event_sends_every_key_of_the_main_block_as_before() {
        for name in NAMES_OF_THE_MAIN_BLOCK {
            let code = scan_code(name).unwrap();
            for (event, up) in [(KeyEvent::down(code), false), (KeyEvent::up(code), true)] {
                assert_eq!(
                    scan_event(&event).unwrap(),
                    ScanEvent {
                        scan: code.get(),
                        extended: false,
                        up
                    },
                    "`{name}`"
                );
            }
        }
    }

    #[test]
    fn scan_event_refuses_a_code_without_a_row() {
        let err = scan_event(&KeyEvent::down(ScanCode::new(200))).unwrap_err();
        assert_eq!(
            err.0,
            "scancode 200 is outside the pass-through range (1-88); \
             extended keys are not translated yet"
        );
    }

    #[test]
    fn key_read_fixes_the_navigation_keys_and_leaves_the_rest_to_the_layout() {
        assert_eq!(
            key_read(ScanCode::new(103)),
            Some(KeyRead::Fixed(vec![0x26]))
        );
        assert_eq!(key_read(ScanCode::new(30)), Some(KeyRead::ByLayout(30)));
        assert_eq!(key_read(ScanCode::new(200)), None);
        for name in NAMES_OF_THE_MAIN_BLOCK {
            let code = scan_code(name).unwrap();
            assert_eq!(
                key_read(code),
                Some(KeyRead::ByLayout(code.get())),
                "`{name}`"
            );
        }
    }

    #[test]
    fn the_main_block_names_are_key_names() {
        for name in NAMES_OF_THE_MAIN_BLOCK {
            assert!(KEY_NAMES.contains(&name), "`{name}`");
        }
    }
}
