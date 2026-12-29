//! A Stream Deck shortcut as Plinth `keys`: the key by its `Qt::Key`
//! (`QTKeyCode`), or by its Win32 virtual key (`VKeyCode`) in a profile
//! made on Windows, and the modifiers by their flags. The Qt codes are those of
//! `qnamespace.h` in Qt 6.8; a letter, a digit or a sign is its ASCII code
//! (an upper-case letter), and a sign typed with Shift is the sign itself,
//! not its key, so it goes to its key on a US keyboard with `shift`.

use super::model::{SdHotkey, SdOs, QT_KEY_UNKNOWN};

/// A key Plinth does not know, by the codes the profile has of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UnknownKey {
    pub qt: i64,
    pub vk: i64,
}

/// A shortcut translated: Plinth's `keys`, and the shortcut as the profile
/// wrote it when its Cmd became Ctrl.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Chord {
    pub keys: String,
    pub cmd_became_ctrl: Option<String>,
}

/// The Plinth key of the `Qt::Key` `code`, and whether it is typed with
/// Shift (a sign over another key, as `+` over `=`).
pub fn qt_key(code: i64) -> Option<(&'static str, bool)> {
    let plain = |name| Some((name, false));
    let shifted = |name| Some((name, true));
    match code {
        0x20 => plain("space"),
        // `0`-`9`.
        0x30..=0x39 => plain(DIGITS[usize::try_from(code - 0x30).ok()?]),
        // `A`-`Z`, as the lower-case key.
        0x41..=0x5a => plain(LETTERS[usize::try_from(code - 0x41).ok()?]),
        0x2d => plain("-"),
        0x3d => plain("="),
        0x5b => plain("["),
        0x5d => plain("]"),
        0x3b => plain(";"),
        0x27 => plain("'"),
        0x60 => plain("`"),
        0x5c => plain("\\"),
        0x2c => plain(","),
        0x2e => plain("."),
        0x2f => plain("/"),
        // The signs over the digits.
        0x21 => shifted("1"),
        0x40 => shifted("2"),
        0x23 => shifted("3"),
        0x24 => shifted("4"),
        0x25 => shifted("5"),
        0x5e => shifted("6"),
        0x26 => shifted("7"),
        0x2a => shifted("8"),
        0x28 => shifted("9"),
        0x29 => shifted("0"),
        // The signs over the other keys.
        0x5f => shifted("-"),
        0x2b => shifted("="),
        0x7b => shifted("["),
        0x7d => shifted("]"),
        0x3a => shifted(";"),
        0x22 => shifted("'"),
        0x7e => shifted("`"),
        0x7c => shifted("\\"),
        0x3c => shifted(","),
        0x3e => shifted("."),
        0x3f => shifted("/"),
        0x0100_0000 => plain("esc"),
        0x0100_0001 => plain("tab"),
        0x0100_0003 => plain("backspace"),
        0x0100_0004 => plain("enter"),
        0x0100_0005 => plain("numenter"),
        0x0100_0006 => plain("insert"),
        0x0100_0007 => plain("delete"),
        0x0100_0009 => plain("printscreen"),
        0x0100_0010 => plain("home"),
        0x0100_0011 => plain("end"),
        0x0100_0012 => plain("left"),
        0x0100_0013 => plain("up"),
        0x0100_0014 => plain("right"),
        0x0100_0015 => plain("down"),
        0x0100_0016 => plain("pageup"),
        0x0100_0017 => plain("pagedown"),
        0x0100_0020 => plain("shift"),
        0x0100_0021 => plain("ctrl"),
        0x0100_0022 => plain("win"),
        0x0100_0023 => plain("alt"),
        0x0100_0024 => plain("capslock"),
        0x0100_0025 => plain("numlock"),
        0x0100_0026 => plain("scrolllock"),
        // `Key_F1` to `Key_F24`.
        0x0100_0030..=0x0100_0047 => plain(F_KEYS[usize::try_from(code - 0x0100_0030).ok()?]),
        0x0100_0055 => plain("menu"),
        0x0100_0070 => plain("volumedown"),
        0x0100_0071 => plain("mute"),
        0x0100_0072 => plain("volumeup"),
        0x0100_0080 => plain("playpause"),
        0x0100_0081 => plain("stop"),
        0x0100_0082 => plain("prevtrack"),
        0x0100_0083 => plain("nexttrack"),
        0x0100_0086 => plain("playpause"),
        _ => None,
    }
}

/// The Plinth key of the Win32 virtual key `code`, by the `VK_` constants
/// of `Win32/UI/Input/KeyboardAndMouse`. A virtual key is the physical key:
/// Shift, when it is pressed, is one of the shortcut's modifiers.
pub fn vk_key(code: i64) -> Option<&'static str> {
    let key = match code {
        8 => "backspace",
        9 => "tab",
        13 => "enter",
        16 | 160 => "shift",
        17 | 162 => "ctrl",
        18 | 164 => "alt",
        20 => "capslock",
        27 => "esc",
        32 => "space",
        33 => "pageup",
        34 => "pagedown",
        35 => "end",
        36 => "home",
        37 => "left",
        38 => "up",
        39 => "right",
        40 => "down",
        44 => "printscreen",
        45 => "insert",
        46 => "delete",
        // `0`-`9`.
        48..=57 => DIGITS[usize::try_from(code - 48).ok()?],
        // `A`-`Z`.
        65..=90 => LETTERS[usize::try_from(code - 65).ok()?],
        91 | 92 => "win",
        93 => "menu",
        // `VK_NUMPAD0`-`VK_NUMPAD9`.
        96..=105 => NUMPAD[usize::try_from(code - 96).ok()?],
        106 => "nummultiply",
        107 => "numplus",
        109 => "numminus",
        110 => "numdecimal",
        111 => "numdivide",
        // `VK_F1`-`VK_F24`.
        112..=135 => F_KEYS[usize::try_from(code - 112).ok()?],
        144 => "numlock",
        145 => "scrolllock",
        161 => "rshift",
        163 => "rctrl",
        165 => "ralt",
        173 => "mute",
        174 => "volumedown",
        175 => "volumeup",
        176 => "nexttrack",
        177 => "prevtrack",
        178 => "stop",
        179 => "playpause",
        186 => ";",
        187 => "=",
        188 => ",",
        189 => "-",
        190 => ".",
        191 => "/",
        192 => "`",
        219 => "[",
        220 => "\\",
        221 => "]",
        222 => "'",
        _ => return None,
    };
    Some(key)
}

const NUMPAD: [&str; 10] = [
    "num0", "num1", "num2", "num3", "num4", "num5", "num6", "num7", "num8", "num9",
];

const DIGITS: [&str; 10] = ["0", "1", "2", "3", "4", "5", "6", "7", "8", "9"];

const LETTERS: [&str; 26] = [
    "a", "b", "c", "d", "e", "f", "g", "h", "i", "j", "k", "l", "m", "n", "o", "p", "q", "r", "s",
    "t", "u", "v", "w", "x", "y", "z",
];

const F_KEYS: [&str; 24] = [
    "f1", "f2", "f3", "f4", "f5", "f6", "f7", "f8", "f9", "f10", "f11", "f12", "f13", "f14", "f15",
    "f16", "f17", "f18", "f19", "f20", "f21", "f22", "f23", "f24",
];

/// The shortcut of `hotkey`, made on `os`, as Plinth `keys`: the
/// modifiers `ctrl`, `shift`, `alt` and the one of Cmd, in that order and
/// each once, then the key. The key is its virtual key on Windows, when the
/// table has it, and its Qt key otherwise; elsewhere `VKeyCode` is the
/// system's own code, so only the Qt key is read. Cmd is `win` on Windows
/// and `ctrl` elsewhere, and then the shortcut as written comes along. A
/// key Plinth does not know is an [`UnknownKey`], with both its
/// codes.
pub fn hotkey_keys(hotkey: &SdHotkey, os: SdOs) -> Result<Chord, UnknownKey> {
    let unknown = || UnknownKey {
        qt: hotkey.qt_key_code.unwrap_or(QT_KEY_UNKNOWN),
        vk: hotkey.v_key_code.unwrap_or(-1),
    };
    let by_vk = match os {
        SdOs::Windows => hotkey.v_key_code.and_then(vk_key).map(|key| (key, false)),
        SdOs::MacOs => None,
    };
    let (key, typed_with_shift) = by_vk
        .or_else(|| hotkey.qt_key_code.and_then(qt_key))
        .ok_or_else(unknown)?;
    let shift = hotkey.shift() || typed_with_shift;
    let cmd = match os {
        SdOs::Windows => "win",
        SdOs::MacOs => "ctrl",
    };
    let wanted = [
        (hotkey.ctrl(), "ctrl"),
        (shift, "shift"),
        (hotkey.option(), "alt"),
        (hotkey.cmd(), cmd),
    ];
    let mut parts: Vec<&str> = Vec::new();
    for (on, name) in wanted {
        // A modifier once, and never as a modifier of itself.
        if on && !parts.contains(&name) && name != key {
            parts.push(name);
        }
    }
    parts.push(key);
    let cmd_became_ctrl = (hotkey.cmd() && os != SdOs::Windows).then(|| {
        let written = [
            (hotkey.ctrl(), "ctrl"),
            (shift, "shift"),
            (hotkey.option(), "option"),
            (true, "cmd"),
        ];
        let mut original: Vec<&str> = written
            .into_iter()
            .filter_map(|(on, name)| on.then_some(name))
            .collect();
        original.push(key);
        original.join("+")
    });
    Ok(Chord {
        keys: parts.join("+"),
        cmd_became_ctrl,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::key_names::parse_chord;

    /// A slot of `qt` with no modifier and no virtual key.
    fn qt(code: i64) -> SdHotkey {
        SdHotkey {
            qt_key_code: Some(code),
            ..SdHotkey::default()
        }
    }

    fn keys(hotkey: SdHotkey) -> String {
        hotkey_keys(&hotkey, SdOs::MacOs).unwrap().keys
    }

    #[test]
    fn qt_codes_become_plinth_keys() {
        assert_eq!(keys(qt(68)), "d");
        assert_eq!(keys(qt(0x0100_0012)), "left");
        assert_eq!(keys(qt(0x0100_0035)), "f6");
        assert_eq!(keys(qt(0x0100_0047)), "f24");
        assert_eq!(keys(qt(0x0100_0004)), "enter");
        assert_eq!(keys(qt(0x0100_0005)), "numenter");
        assert_eq!(keys(qt(0x0100_0086)), "playpause");
    }

    #[test]
    fn a_sign_typed_with_shift_goes_to_its_key() {
        let with_shift = |code| SdHotkey {
            key_shift: Some(true),
            ..qt(code)
        };
        assert_eq!(keys(with_shift(43)), "shift+=");
        // `!`, over 1.
        assert_eq!(keys(with_shift(33)), "shift+1");
        // The sign is typed with Shift even when the slot does not say so.
        assert_eq!(keys(qt(0x7c)), "shift+\\");
    }

    #[test]
    fn cmd_becomes_ctrl_outside_windows_and_says_so() {
        let all = SdHotkey {
            key_ctrl: Some(true),
            key_option: Some(true),
            key_cmd: Some(true),
            ..qt(68)
        };
        assert_eq!(
            hotkey_keys(&all, SdOs::MacOs),
            Ok(Chord {
                keys: "ctrl+alt+d".into(),
                cmd_became_ctrl: Some("ctrl+option+cmd+d".into()),
            })
        );
        // Without Cmd there is nothing to tell.
        let no_cmd = SdHotkey {
            key_cmd: None,
            ..all
        };
        assert_eq!(
            hotkey_keys(&no_cmd, SdOs::MacOs).unwrap().cmd_became_ctrl,
            None
        );
    }

    #[test]
    fn an_empty_slot_is_an_unknown_key() {
        let empty = SdHotkey {
            v_key_code: Some(-1),
            ..qt(33_554_431)
        };
        assert_eq!(
            hotkey_keys(&empty, SdOs::MacOs),
            Err(UnknownKey {
                qt: 33_554_431,
                vk: -1
            })
        );
    }

    /// A slot of a profile made on Windows with the virtual key `code` and
    /// no Qt key, so only the virtual key can tell it.
    fn vk(code: i64) -> SdHotkey {
        SdHotkey {
            v_key_code: Some(code),
            native_code: Some(code),
            ..qt(QT_KEY_UNKNOWN)
        }
    }

    fn on_windows(hotkey: SdHotkey) -> String {
        hotkey_keys(&hotkey, SdOs::Windows).unwrap().keys
    }

    #[test]
    fn virtual_keys_become_plinth_keys_on_windows() {
        let table = [
            (37, "left"),
            (121, "f10"),
            (135, "f24"),
            (189, "-"),
            (221, "]"),
            (13, "enter"),
            (96, "num0"),
            (107, "numplus"),
            (179, "playpause"),
        ];
        for (code, key) in table {
            assert_eq!(on_windows(vk(code)), key, "VK {code}");
        }
        // The virtual key wins over the Qt key: the numpad's 0 is `Key_0`
        // for Qt, and `+` typed with Shift is the `=` key.
        assert_eq!(
            on_windows(SdHotkey {
                v_key_code: Some(96),
                ..qt(48)
            }),
            "num0"
        );
        let plus = SdHotkey {
            key_shift: Some(true),
            v_key_code: Some(187),
            ..qt(43)
        };
        assert_eq!(on_windows(plus), "shift+=");
    }

    #[test]
    fn a_virtual_key_not_in_the_table_uses_the_qt_key() {
        // `VK_CLEAR`, 12, is not in the table.
        let clear_d = SdHotkey {
            v_key_code: Some(12),
            ..qt(68)
        };
        assert_eq!(on_windows(clear_d), "d");
        // Neither knows the key: both codes go with the note.
        assert_eq!(
            hotkey_keys(&vk(12), SdOs::Windows),
            Err(UnknownKey {
                qt: QT_KEY_UNKNOWN,
                vk: 12
            })
        );
    }

    #[test]
    fn virtual_keys_are_read_only_on_windows() {
        // On macOS the field holds the Mac's own key code: R is 15 there.
        let r = SdHotkey {
            v_key_code: Some(15),
            ..qt(82)
        };
        assert_eq!(keys(r), "r");
        let left = SdHotkey {
            v_key_code: Some(37),
            ..qt(68)
        };
        assert_eq!(keys(left), "d");
    }

    #[test]
    fn cmd_is_the_windows_key_on_windows_with_no_note() {
        // Ctrl and Cmd, as bits only.
        let ctrl_win_1 = SdHotkey {
            key_modifiers: Some(10),
            ..vk(49)
        };
        assert_eq!(
            hotkey_keys(&ctrl_win_1, SdOs::Windows),
            Ok(Chord {
                keys: "ctrl+win+1".into(),
                cmd_became_ctrl: None,
            })
        );
    }

    #[test]
    fn the_virtual_keys_are_those_of_win32() {
        // `VK_` constants of the `windows` crate 0.62.2, and their keys.
        let mut table: Vec<(i64, String)> = [
            (8, "backspace"),
            (9, "tab"),
            (13, "enter"),
            (16, "shift"),
            (17, "ctrl"),
            (18, "alt"),
            (20, "capslock"),
            (27, "esc"),
            (32, "space"),
            (33, "pageup"),
            (34, "pagedown"),
            (35, "end"),
            (36, "home"),
            (37, "left"),
            (38, "up"),
            (39, "right"),
            (40, "down"),
            (44, "printscreen"),
            (45, "insert"),
            (46, "delete"),
            (91, "win"),
            (92, "win"),
            (93, "menu"),
            (106, "nummultiply"),
            (107, "numplus"),
            (109, "numminus"),
            (110, "numdecimal"),
            (111, "numdivide"),
            (144, "numlock"),
            (145, "scrolllock"),
            (160, "shift"),
            (161, "rshift"),
            (162, "ctrl"),
            (163, "rctrl"),
            (164, "alt"),
            (165, "ralt"),
            (173, "mute"),
            (174, "volumedown"),
            (175, "volumeup"),
            (176, "nexttrack"),
            (177, "prevtrack"),
            (178, "stop"),
            (179, "playpause"),
            (186, ";"),
            (187, "="),
            (188, ","),
            (189, "-"),
            (190, "."),
            (191, "/"),
            (192, "`"),
            (219, "["),
            (220, "\\"),
            (221, "]"),
            (222, "'"),
        ]
        .into_iter()
        .map(|(code, key)| (code, key.to_string()))
        .collect();
        table.extend((0..10).map(|n| (48 + n, n.to_string())));
        table.extend(('a'..='z').zip(65..).map(|(c, code)| (code, c.to_string())));
        table.extend((0..10).map(|n| (96 + n, format!("num{n}"))));
        table.extend((1..=24).map(|n| (111 + n, format!("f{n}"))));
        for (code, key) in &table {
            assert_eq!(vk_key(*code), Some(key.as_str()), "VK {code}");
        }
        assert_eq!(table.len(), 124);
    }

    #[test]
    fn every_virtual_key_of_the_table_is_a_plinth_key() {
        let mut known = 0;
        for code in -1..=300 {
            if let Some(key) = vk_key(code) {
                parse_chord(key).unwrap_or_else(|e| panic!("VK {code} → {key}: {}", e));
                known += 1;
            }
        }
        assert_eq!(known, 124);
    }

    #[test]
    fn every_key_of_the_table_is_a_plinth_key() {
        let codes = (0x20..0x80).chain(0x0100_0000..0x0100_0090);
        let mut known = 0;
        for code in codes {
            if let Some((key, _)) = qt_key(code) {
                parse_chord(key).unwrap_or_else(|e| panic!("{code:#x} → {key}: {}", e));
                known += 1;
            }
        }
        assert!(known > 90, "{known} keys");
    }
}
