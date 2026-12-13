//! A Stream Deck shortcut as Plinth `keys`: the key by its `Qt::Key`
//! (`QTKeyCode`), the modifiers by their flags. The Qt codes are those of
//! `qnamespace.h` in Qt 6.8; a letter, a digit or a sign is its ASCII code
//! (an upper-case letter), and a sign typed with Shift is the sign itself,
//! not its key, so it goes to its key on a US keyboard with `shift`.

use super::model::{SdHotkey, SdOs, QT_KEY_UNKNOWN};
use super::NoteReason;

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
/// each once, then the key. Cmd is `win` on Windows and `ctrl` elsewhere,
/// and then the shortcut as written comes along. A key Plinth does not know
/// is [`NoteReason::UnknownKey`], with both its codes.
pub fn hotkey_keys(hotkey: &SdHotkey, os: SdOs) -> Result<Chord, NoteReason> {
    let unknown = || NoteReason::UnknownKey {
        qt: hotkey.qt_key_code.unwrap_or(QT_KEY_UNKNOWN),
        vk: hotkey.v_key_code.unwrap_or(-1),
    };
    let (key, typed_with_shift) = hotkey.qt_key_code.and_then(qt_key).ok_or_else(unknown)?;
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
            Err(NoteReason::UnknownKey {
                qt: 33_554_431,
                vk: -1
            })
        );
    }

    #[test]
    fn every_key_of_the_table_is_a_plinth_key() {
        let codes = (0x20..0x80).chain(0x0100_0000..0x0100_0090);
        let mut known = 0;
        for code in codes {
            if let Some((key, _)) = qt_key(code) {
                parse_chord(key).unwrap_or_else(|e| panic!("{code:#x} → {key}: {}", e.0));
                known += 1;
            }
        }
        assert!(known > 90, "{known} keys");
    }
}
