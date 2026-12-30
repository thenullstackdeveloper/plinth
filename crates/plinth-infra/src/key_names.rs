//! Key names a template may use in `keys` (`"m"`, `"shift+1"`), mapped to
//! evdev scancodes.
//!
//! This is the template's own vocabulary, separate from the Star Citizen
//! tokens of `keybinds_sc`. Every name in [`KEY_NAMES`] has a row in
//! `win_keys`, the table of how a key is sent and read on Windows, and a test
//! holds it so: a template cannot ask for a key that would fail later. The
//! main block (letters, digits, `f1`-`f12`, punctuation, the left-hand
//! modifiers), the arrows and navigation keys, the numpad (`num0`-`num9`,
//! with its operators in words, since `+` splits a chord), `win`, the
//! right-hand modifiers, the locks, `printscreen`, `menu`, `f13`-`f24` and
//! the media keys are nameable, and `iso`, the key European keyboards have
//! between the left shift and `z` and the one of the United States lacks. The
//! right-hand modifiers are keys of their own, never modifiers of a chord.

use plinth_application::{KeyProblem, TemplateError};
use plinth_domain::{InvalidCode, KeyChord, ScanCode};

/// The modifiers a chord may hold around its key (the left-hand ones).
const MODIFIERS: [&str; 4] = ["shift", "ctrl", "alt", "win"];

/// Every key name [`scan_code`] knows, in lower case.
pub const KEY_NAMES: &[&str] = &[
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
    "up",
    "down",
    "left",
    "right",
    "home",
    "end",
    "pageup",
    "pagedown",
    "insert",
    "delete",
    "num0",
    "num1",
    "num2",
    "num3",
    "num4",
    "num5",
    "num6",
    "num7",
    "num8",
    "num9",
    "nummultiply",
    "numminus",
    "numplus",
    "numdecimal",
    "numdivide",
    "numenter",
    "numlock",
    "scrolllock",
    "capslock",
    "win",
    "rshift",
    "rctrl",
    "ralt",
    "printscreen",
    "menu",
    "f13",
    "f14",
    "f15",
    "f16",
    "f17",
    "f18",
    "f19",
    "f20",
    "f21",
    "f22",
    "f23",
    "f24",
    "mute",
    "volumedown",
    "volumeup",
    "playpause",
    "nexttrack",
    "prevtrack",
    "stop",
    "iso",
];

/// Maps a lowercase key name to its evdev scancode.
pub fn scan_code(name: &str) -> Option<ScanCode> {
    let code = match name {
        "esc" => 1,
        "1" => 2,
        "2" => 3,
        "3" => 4,
        "4" => 5,
        "5" => 6,
        "6" => 7,
        "7" => 8,
        "8" => 9,
        "9" => 10,
        "0" => 11,
        "-" => 12,
        "=" => 13,
        "backspace" => 14,
        "tab" => 15,
        "q" => 16,
        "w" => 17,
        "e" => 18,
        "r" => 19,
        "t" => 20,
        "y" => 21,
        "u" => 22,
        "i" => 23,
        "o" => 24,
        "p" => 25,
        "[" => 26,
        "]" => 27,
        "enter" => 28,
        "ctrl" => 29,
        "a" => 30,
        "s" => 31,
        "d" => 32,
        "f" => 33,
        "g" => 34,
        "h" => 35,
        "j" => 36,
        "k" => 37,
        "l" => 38,
        ";" => 39,
        "'" => 40,
        "`" => 41,
        "shift" => 42,
        "\\" => 43,
        "z" => 44,
        "x" => 45,
        "c" => 46,
        "v" => 47,
        "b" => 48,
        "n" => 49,
        "m" => 50,
        "," => 51,
        "." => 52,
        "/" => 53,
        "rshift" => 54,
        "nummultiply" => 55,
        "alt" => 56,
        "space" => 57,
        "capslock" => 58,
        "f1" => 59,
        "f2" => 60,
        "f3" => 61,
        "f4" => 62,
        "f5" => 63,
        "f6" => 64,
        "f7" => 65,
        "f8" => 66,
        "f9" => 67,
        "f10" => 68,
        "numlock" => 69,
        "scrolllock" => 70,
        "num7" => 71,
        "num8" => 72,
        "num9" => 73,
        "numminus" => 74,
        "num4" => 75,
        "num5" => 76,
        "num6" => 77,
        "numplus" => 78,
        "num1" => 79,
        "num2" => 80,
        "num3" => 81,
        "num0" => 82,
        "numdecimal" => 83,
        "iso" => 86,
        "f11" => 87,
        "f12" => 88,
        "numenter" => 96,
        "rctrl" => 97,
        "numdivide" => 98,
        "printscreen" => 99,
        "ralt" => 100,
        "home" => 102,
        "up" => 103,
        "pageup" => 104,
        "left" => 105,
        "right" => 106,
        "end" => 107,
        "down" => 108,
        "pagedown" => 109,
        "insert" => 110,
        "delete" => 111,
        "mute" => 113,
        "volumedown" => 114,
        "volumeup" => 115,
        "win" => 125,
        "menu" => 127,
        "nexttrack" => 163,
        "playpause" => 164,
        "prevtrack" => 165,
        "stop" => 166,
        "f13" => 183,
        "f14" => 184,
        "f15" => 185,
        "f16" => 186,
        "f17" => 187,
        "f18" => 188,
        "f19" => 189,
        "f20" => 190,
        "f21" => 191,
        "f22" => 192,
        "f23" => 193,
        "f24" => 194,
        _ => return None,
    };
    Some(ScanCode::new(code))
}

/// Parses one step of `keys`: `mod+…+key`, case-insensitive, with spaces
/// around `+` ignored. Every token but the last must be a modifier.
pub fn parse_chord(text: &str) -> Result<KeyChord, TemplateError> {
    let lower = text.to_lowercase();
    let tokens: Vec<&str> = lower.split('+').map(str::trim).collect();
    let (key, modifiers) = tokens
        .split_last()
        .ok_or_else(|| TemplateError::Unexpected(format!("empty key step `{text}`")))?;

    let lookup = |name: &str| {
        scan_code(name).ok_or_else(|| {
            TemplateError::Keys(KeyProblem::UnknownName {
                name: name.to_string(),
                text: text.to_string(),
            })
        })
    };

    let mut codes = Vec::with_capacity(modifiers.len());
    for name in modifiers {
        if !MODIFIERS.contains(name) {
            return Err(TemplateError::Keys(KeyProblem::NotAModifier {
                name: (*name).to_string(),
                text: text.to_string(),
            }));
        }
        codes.push(lookup(name)?);
    }
    let key = lookup(key)?;
    KeyChord::new(codes, key).map_err(|e| match e.code {
        InvalidCode::InvalidChord { code } => TemplateError::Keys(KeyProblem::Twice {
            text: text.to_string(),
            code,
        }),
        _ => e.into(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::win_keys::win_key;

    fn code(name: &str) -> u16 {
        scan_code(name)
            .unwrap_or_else(|| panic!("`{name}` has no code"))
            .get()
    }

    #[test]
    fn scan_code_matches_the_table() {
        assert_eq!(code("a"), 30);
        assert_eq!(code("m"), 50);
        assert_eq!(code("0"), 11);
        assert_eq!(code("1"), 2);
        assert_eq!(code("f1"), 59);
        assert_eq!(code("f10"), 68);
        assert_eq!(code("f11"), 87);
        assert_eq!(code("f12"), 88);
        assert_eq!(code("shift"), 42);
        assert_eq!(code("ctrl"), 29);
        assert_eq!(code("alt"), 56);
        assert_eq!(code("space"), 57);
        assert_eq!(code("esc"), 1);
        assert_eq!(code("`"), 41);
        assert_eq!(code("\\"), 43);
        assert_eq!(scan_code("f25"), None);
    }

    #[test]
    fn every_key_name_has_a_code() {
        for name in KEY_NAMES {
            assert!(scan_code(name).is_some(), "`{name}` has no code");
        }
    }

    #[test]
    fn every_key_name_has_a_windows_key() {
        for name in KEY_NAMES {
            let chord = parse_chord(name).unwrap_or_else(|e| panic!("`{name}`: {}", e));
            assert!(
                win_key(chord.key()).is_some(),
                "`{name}` ({}) cannot be sent on Windows",
                chord.key().get()
            );
        }
    }

    #[test]
    fn parse_chord_names_the_arrows_and_the_navigation_keys() {
        let up = parse_chord("up").unwrap();
        assert_eq!(up.modifiers(), &[] as &[ScanCode]);
        assert_eq!(up.key(), ScanCode::new(103));
        assert_eq!(parse_chord("UP").unwrap(), up);

        let right = parse_chord("shift+right").unwrap();
        assert_eq!(right.modifiers(), &[ScanCode::new(42)]);
        assert_eq!(right.key(), ScanCode::new(106));

        for (name, code) in [
            ("up", 103),
            ("down", 108),
            ("left", 105),
            ("right", 106),
            ("home", 102),
            ("end", 107),
            ("pageup", 104),
            ("pagedown", 109),
            ("insert", 110),
            ("delete", 111),
        ] {
            let chord = parse_chord(name).unwrap_or_else(|e| panic!("`{name}`: {}", e));
            assert_eq!(chord.key(), ScanCode::new(code), "`{name}`");
            assert!(KEY_NAMES.contains(&name), "`{name}` is not in KEY_NAMES");
        }
    }

    #[test]
    fn parse_chord_names_the_rest_of_the_keys() {
        for (name, code) in [
            ("num0", 82),
            ("num1", 79),
            ("num2", 80),
            ("num3", 81),
            ("num4", 75),
            ("num5", 76),
            ("num6", 77),
            ("num7", 71),
            ("num8", 72),
            ("num9", 73),
            ("nummultiply", 55),
            ("numminus", 74),
            ("numplus", 78),
            ("numdecimal", 83),
            ("numdivide", 98),
            ("numenter", 96),
            ("numlock", 69),
            ("scrolllock", 70),
            ("capslock", 58),
            ("win", 125),
            ("rshift", 54),
            ("rctrl", 97),
            ("ralt", 100),
            ("printscreen", 99),
            ("menu", 127),
            ("f13", 183),
            ("f14", 184),
            ("f15", 185),
            ("f16", 186),
            ("f17", 187),
            ("f18", 188),
            ("f19", 189),
            ("f20", 190),
            ("f21", 191),
            ("f22", 192),
            ("f23", 193),
            ("f24", 194),
            ("mute", 113),
            ("volumedown", 114),
            ("volumeup", 115),
            ("playpause", 164),
            ("nexttrack", 163),
            ("prevtrack", 165),
            ("stop", 166),
        ] {
            let chord = parse_chord(name).unwrap_or_else(|e| panic!("`{name}`: {}", e));
            assert_eq!(chord.modifiers(), &[] as &[ScanCode], "`{name}`");
            assert_eq!(chord.key(), ScanCode::new(code), "`{name}`");
            assert!(KEY_NAMES.contains(&name), "`{name}` is not in KEY_NAMES");
        }
        assert_eq!(parse_chord("NumEnter").unwrap().key(), ScanCode::new(96));
    }

    #[test]
    fn win_is_a_modifier() {
        let peek = parse_chord("win+d").unwrap();
        assert_eq!(peek.modifiers(), &[ScanCode::new(125)]);
        assert_eq!(peek.key(), ScanCode::new(32));

        let chord = parse_chord("ctrl+win+left").unwrap();
        assert_eq!(chord.modifiers(), &[ScanCode::new(29), ScanCode::new(125)]);
        assert_eq!(chord.key(), ScanCode::new(105));
    }

    #[test]
    fn a_right_hand_modifier_is_only_a_key() {
        assert_eq!(parse_chord("ralt").unwrap().key(), ScanCode::new(100));
        for (text, name) in [
            ("ralt+a", "ralt"),
            ("rshift+a", "rshift"),
            ("rctrl+a", "rctrl"),
        ] {
            let err = parse_chord(text).unwrap_err();
            assert_eq!(
                err.to_string(),
                format!("`{name}` in `{text}` is not a modifier (shift, ctrl, alt, win)")
            );
        }
    }

    #[test]
    fn parse_chord_is_case_and_space_insensitive() {
        let chord = parse_chord("Shift + 1").unwrap();
        assert_eq!(chord, parse_chord("shift+1").unwrap());
        assert_eq!(chord.modifiers(), &[ScanCode::new(42)]);
        assert_eq!(chord.key(), ScanCode::new(2));
    }

    #[test]
    fn parse_chord_keeps_the_modifier_order() {
        let chord = parse_chord("ctrl+shift+1").unwrap();
        assert_eq!(chord.modifiers(), &[ScanCode::new(29), ScanCode::new(42)]);
    }

    #[test]
    fn parse_chord_rejects_unknown_name() {
        let err = parse_chord("f25").unwrap_err();
        assert_eq!(err.to_string(), "unknown key name `f25` in `f25`");
    }

    #[test]
    fn parse_chord_rejects_non_modifier_prefix() {
        let err = parse_chord("a+b").unwrap_err();
        assert_eq!(
            err.to_string(),
            "`a` in `a+b` is not a modifier (shift, ctrl, alt, win)"
        );
    }

    #[test]
    fn parse_chord_rejects_repeated_modifier() {
        assert!(parse_chord("shift+shift+1").is_err());
    }

    #[test]
    fn the_iso_key_goes_with_modifiers_and_is_not_one() {
        let chord = parse_chord("Shift + ISO").unwrap();
        assert_eq!(chord.modifiers(), &[ScanCode::new(42)]);
        assert_eq!(chord.key(), ScanCode::new(86));
        assert_eq!(
            parse_chord("iso+a").unwrap_err().to_string(),
            "`iso` in `iso+a` is not a modifier (shift, ctrl, alt, win)"
        );
    }
}
