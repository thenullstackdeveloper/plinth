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
//! keyboard layout in use gives them, except the numpad, the locks and the
//! right shift, which read by their own fixed virtual key whatever the
//! layout. A numpad digit or its decimal point gives a navigation key's
//! virtual key with Num Lock off, so it reads down while either is. Past the
//! main block, the arrows and navigation keys, the numpad's divide and enter,
//! the right ctrl and alt, the left win, print screen, menu and the media keys
//! are extended; F13 to F24 are not. A code without a row cannot be sent.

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
        // The keys of the main block that cannot be read by layout, as they
        // read the same whatever it is: (virtual key, with Num Lock off).
        let (vk, vk_without_numlock) = match code {
            54 => (Some(0xA1), None),       // rshift
            55 => (Some(0x6A), None),       // nummultiply
            58 => (Some(0x14), None),       // capslock
            69 => (Some(0x90), None),       // numlock
            70 => (Some(0x91), None),       // scrolllock
            71 => (Some(0x67), Some(0x24)), // num7, home
            72 => (Some(0x68), Some(0x26)), // num8, up
            73 => (Some(0x69), Some(0x21)), // num9, pageup
            74 => (Some(0x6D), None),       // numminus
            75 => (Some(0x64), Some(0x25)), // num4, left
            76 => (Some(0x65), Some(0x0C)), // num5, clear
            77 => (Some(0x66), Some(0x27)), // num6, right
            78 => (Some(0x6B), None),       // numplus
            79 => (Some(0x61), Some(0x23)), // num1, end
            80 => (Some(0x62), Some(0x28)), // num2, down
            81 => (Some(0x63), Some(0x22)), // num3, pagedown
            82 => (Some(0x60), Some(0x2D)), // num0, insert
            83 => (Some(0x6E), Some(0x2E)), // numdecimal, delete
            _ => (None, None),
        };
        return Some(WinKey {
            scan: code,
            extended: false,
            vk,
            vk_without_numlock,
        });
    }
    // The keys past the main block: (scan, extended, virtual key).
    let (scan, extended, vk) = match code {
        96 => (0x1C, true, 0x0D),   // numenter
        97 => (0x1D, true, 0xA3),   // rctrl
        98 => (0x35, true, 0x6F),   // numdivide
        99 => (0x37, true, 0x2C),   // printscreen
        100 => (0x38, true, 0xA5),  // ralt
        102 => (0x47, true, 0x24),  // home
        103 => (0x48, true, 0x26),  // up
        104 => (0x49, true, 0x21),  // pageup
        105 => (0x4B, true, 0x25),  // left
        106 => (0x4D, true, 0x27),  // right
        107 => (0x4F, true, 0x23),  // end
        108 => (0x50, true, 0x28),  // down
        109 => (0x51, true, 0x22),  // pagedown
        110 => (0x52, true, 0x2D),  // insert
        111 => (0x53, true, 0x2E),  // delete
        113 => (0x20, true, 0xAD),  // mute
        114 => (0x2E, true, 0xAE),  // volumedown
        115 => (0x30, true, 0xAF),  // volumeup
        125 => (0x5B, true, 0x5B),  // win
        127 => (0x5D, true, 0x5D),  // menu
        163 => (0x19, true, 0xB0),  // nexttrack
        164 => (0x22, true, 0xB3),  // playpause
        165 => (0x10, true, 0xB1),  // prevtrack
        166 => (0x24, true, 0xB2),  // stop
        183 => (0x64, false, 0x7C), // f13
        184 => (0x65, false, 0x7D), // f14
        185 => (0x66, false, 0x7E), // f15
        186 => (0x67, false, 0x7F), // f16
        187 => (0x68, false, 0x80), // f17
        188 => (0x69, false, 0x81), // f18
        189 => (0x6A, false, 0x82), // f19
        190 => (0x6B, false, 0x83), // f20
        191 => (0x6C, false, 0x84), // f21
        192 => (0x6D, false, 0x85), // f22
        193 => (0x6E, false, 0x86), // f23
        194 => (0x76, false, 0x87), // f24
        _ => return None,
    };
    Some(WinKey {
        scan,
        extended,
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
    let key = win_key(event.code).ok_or(InputError::NoKey { code: event.code })?;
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

    fn row(scan: u16, extended: bool, vk: u16, vk_without_numlock: Option<u16>) -> Option<WinKey> {
        Some(WinKey {
            scan,
            extended,
            vk: Some(vk),
            vk_without_numlock,
        })
    }

    /// The codes of the main block read by a fixed virtual key: the right
    /// shift, the numpad and the locks.
    const FIXED_IN_THE_MAIN_BLOCK: [u16; 18] = [
        54, 55, 58, 69, 70, 71, 72, 73, 74, 75, 76, 77, 78, 79, 80, 81, 82, 83,
    ];

    #[test]
    fn the_main_block_passes_through_and_is_read_by_layout() {
        assert_eq!(key(30), main_block(30)); // a
        assert_eq!(key(86), main_block(86)); // the 102nd key, `iso`
        for code in (1..=88).filter(|code| !FIXED_IN_THE_MAIN_BLOCK.contains(code)) {
            assert_eq!(key(code), main_block(code), "{code}");
        }
    }

    #[test]
    fn every_code_of_the_main_block_is_sent_as_before() {
        for code in 1..=88 {
            let code = ScanCode::new(code);
            for (event, up) in [(KeyEvent::down(code), false), (KeyEvent::up(code), true)] {
                assert_eq!(
                    scan_event(&event).unwrap(),
                    ScanEvent {
                        scan: code.get(),
                        extended: false,
                        up
                    },
                    "{}",
                    code.get()
                );
            }
        }
    }

    #[test]
    fn the_numpad_the_locks_and_the_right_shift_have_a_fixed_virtual_key() {
        assert_eq!(key(71), row(0x47, false, 0x67, Some(0x24))); // num7
        assert_eq!(key(72), row(0x48, false, 0x68, Some(0x26))); // num8
        assert_eq!(key(73), row(0x49, false, 0x69, Some(0x21))); // num9
        assert_eq!(key(75), row(0x4B, false, 0x64, Some(0x25))); // num4
        assert_eq!(key(76), row(0x4C, false, 0x65, Some(0x0C))); // num5
        assert_eq!(key(77), row(0x4D, false, 0x66, Some(0x27))); // num6
        assert_eq!(key(79), row(0x4F, false, 0x61, Some(0x23))); // num1
        assert_eq!(key(80), row(0x50, false, 0x62, Some(0x28))); // num2
        assert_eq!(key(81), row(0x51, false, 0x63, Some(0x22))); // num3
        assert_eq!(key(82), row(0x52, false, 0x60, Some(0x2D))); // num0
        assert_eq!(key(83), row(0x53, false, 0x6E, Some(0x2E))); // numdecimal
        assert_eq!(key(55), row(0x37, false, 0x6A, None)); // nummultiply
        assert_eq!(key(74), row(0x4A, false, 0x6D, None)); // numminus
        assert_eq!(key(78), row(0x4E, false, 0x6B, None)); // numplus
        assert_eq!(key(69), row(0x45, false, 0x90, None)); // numlock
        assert_eq!(key(70), row(0x46, false, 0x91, None)); // scrolllock
        assert_eq!(key(58), row(0x3A, false, 0x14, None)); // capslock
        assert_eq!(key(54), row(0x36, false, 0xA1, None)); // rshift
    }

    #[test]
    fn the_keys_past_the_main_block_have_their_row() {
        assert_eq!(key(98), row(0x35, true, 0x6F, None)); // numdivide
        assert_eq!(key(96), row(0x1C, true, 0x0D, None)); // numenter
        assert_eq!(key(125), row(0x5B, true, 0x5B, None)); // win
        assert_eq!(key(97), row(0x1D, true, 0xA3, None)); // rctrl
        assert_eq!(key(100), row(0x38, true, 0xA5, None)); // ralt
        assert_eq!(key(99), row(0x37, true, 0x2C, None)); // printscreen
        assert_eq!(key(127), row(0x5D, true, 0x5D, None)); // menu
        assert_eq!(key(113), row(0x20, true, 0xAD, None)); // mute
        assert_eq!(key(114), row(0x2E, true, 0xAE, None)); // volumedown
        assert_eq!(key(115), row(0x30, true, 0xAF, None)); // volumeup
        assert_eq!(key(164), row(0x22, true, 0xB3, None)); // playpause
        assert_eq!(key(163), row(0x19, true, 0xB0, None)); // nexttrack
        assert_eq!(key(165), row(0x10, true, 0xB1, None)); // prevtrack
        assert_eq!(key(166), row(0x24, true, 0xB2, None)); // stop
                                                           // F13 to F23 are 0x64 to 0x6E and F24 is 0x76, none extended.
        for (code, scan, vk) in [
            (183, 0x64, 0x7C),
            (184, 0x65, 0x7D),
            (185, 0x66, 0x7E),
            (186, 0x67, 0x7F),
            (187, 0x68, 0x80),
            (188, 0x69, 0x81),
            (189, 0x6A, 0x82),
            (190, 0x6B, 0x83),
            (191, 0x6C, 0x84),
            (192, 0x6D, 0x85),
            (193, 0x6E, 0x86),
            (194, 0x76, 0x87),
        ] {
            assert_eq!(key(code), row(scan, false, vk, None), "{code}");
        }
    }

    #[test]
    fn scan_event_sends_the_numpad_and_win_with_their_flag() {
        let event = |code: u16| scan_event(&KeyEvent::down(ScanCode::new(code))).unwrap();
        assert_eq!(
            event(96),
            ScanEvent {
                scan: 0x1C,
                extended: true,
                up: false
            }
        );
        assert_eq!(
            event(125),
            ScanEvent {
                scan: 0x5B,
                extended: true,
                up: false
            }
        );
        assert_eq!(
            event(72),
            ScanEvent {
                scan: 0x48,
                extended: false,
                up: false
            }
        );
        assert_eq!(
            event(194),
            ScanEvent {
                scan: 0x76,
                extended: false,
                up: false
            }
        );
    }

    #[test]
    fn key_read_reads_a_numpad_key_by_both_virtual_keys() {
        assert_eq!(
            key_read(ScanCode::new(72)),
            Some(KeyRead::Fixed(vec![0x68, 0x26]))
        );
        assert_eq!(
            key_read(ScanCode::new(125)),
            Some(KeyRead::Fixed(vec![0x5B]))
        );
        assert_eq!(
            key_read(ScanCode::new(55)),
            Some(KeyRead::Fixed(vec![0x6A]))
        );
        assert_eq!(key_read(ScanCode::new(42)), Some(KeyRead::ByLayout(42)));
    }

    #[test]
    fn a_code_without_a_row_has_no_windows_key() {
        assert_eq!(key(0), None);
        assert_eq!(key(89), None);
        assert_eq!(key(101), None);
        assert_eq!(key(112), None);
        assert_eq!(key(119), None); // pause, an E1 sequence
        assert_eq!(key(126), None); // the right win
        assert_eq!(key(182), None);
        assert_eq!(key(195), None);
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
            err.to_string(),
            "scancode 200 has no Windows key: \
             Plinth does not know how to send it"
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

    #[test]
    fn the_iso_key_is_sent() {
        let code = scan_code("iso").expect("`iso` has a code");
        assert_eq!(code, ScanCode::new(86));
        assert!(KEY_NAMES.contains(&"iso"));
        for (event, up) in [(KeyEvent::down(code), false), (KeyEvent::up(code), true)] {
            assert_eq!(
                scan_event(&event).unwrap(),
                ScanEvent {
                    scan: 0x56,
                    extended: false,
                    up
                }
            );
        }
        // What it types changes with the layout, so it is read by it.
        assert_eq!(key_read(code), Some(KeyRead::ByLayout(0x56)));
    }
}
