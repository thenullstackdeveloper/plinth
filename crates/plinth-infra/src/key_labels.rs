//! What is written on the keys of the keyboard in use, to show a key as its
//! user reads it: a template names the keys as the keyboard of the United
//! States has them, so its `;` is the Ñ of a Spanish one. Only what is shown
//! changes: a key is always the one of its place.
//!
//! Windows says it by the layout of the window that has the keys, which is the
//! one they go through: `MapVirtualKeyExW` gives the virtual key of a scancode, and
//! `ToUnicodeEx` what it types. The first can say a sign too, but the letters
//! are always the Latin ones for it, also in a Russian layout.

use std::collections::BTreeMap;

use plinth_application::KeyLabels;
use plinth_domain::ScanCode;

use crate::key_names::{scan_code, KEY_NAMES};

/// None: every key is shown by its name in the format.
#[derive(Debug, Clone, Copy, Default)]
pub struct NoKeyLabels;

impl KeyLabels for NoKeyLabels {
    fn label(&self, _: ScanCode) -> Option<String> {
        None
    }
}

/// The labels `keys` has, by the name of each key in the format. Only the keys
/// that type a sign have one: the letters, the punctuation and `iso`. A digit
/// is left out: a French keyboard writes `&` over its 1, and people call it 1.
pub fn labels_of(keys: &dyn KeyLabels) -> BTreeMap<String, String> {
    KEY_NAMES
        .iter()
        .filter(|name| types_a_sign(name))
        .filter_map(|name| {
            let label = keys.label(scan_code(name)?)?;
            Some((name.to_string(), label))
        })
        .collect()
}

fn types_a_sign(name: &str) -> bool {
    let mut chars = name.chars();
    let only = chars.next().filter(|_| chars.next().is_none());
    name == "iso" || only.is_some_and(|c| !c.is_ascii_digit())
}

/// The sign in `typed`, of which `ToUnicodeEx` wrote `count`: less than zero
/// says that the key is a dead one (`´`), whose sign is there alone, and zero
/// that it types nothing.
#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
fn sign_of(count: i32, typed: &[u16]) -> Option<String> {
    let written = if count < 0 { 1 } else { count as usize };
    let sign = String::from_utf16(typed.get(..written)?).ok()?;
    let is_seen = |c: char| !c.is_control() && !c.is_whitespace();
    (!sign.is_empty() && sign.chars().all(is_seen)).then_some(sign)
}

#[cfg(target_os = "windows")]
pub use on_windows::WindowsKeyLabels;

#[cfg(target_os = "windows")]
mod on_windows {
    use plinth_application::KeyLabels;
    use plinth_domain::ScanCode;
    use windows::core::HSTRING;
    use windows::Win32::Foundation::HWND;
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        GetKeyboardLayout, LoadKeyboardLayoutW, MapVirtualKeyExW, ToUnicodeEx,
        ACTIVATE_KEYBOARD_LAYOUT_FLAGS, HKL, MAPVK_VSC_TO_VK_EX,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        GetForegroundWindow, GetGUIThreadInfo, GetWindowThreadProcessId, GUITHREADINFO,
    };

    use super::sign_of;
    use crate::win_keys::win_key;

    /// Asks `ToUnicodeEx` without touching the keyboard: a dead key asked about
    /// would go on the next letter that is typed.
    const LEAVES_THE_KEYBOARD: u32 = 1 << 2;

    /// The labels of a layout: the one of the window that has the keys, or one by its name.
    #[derive(Debug, Clone, Copy, Default)]
    pub struct WindowsKeyLabels(Option<Layout>);

    /// The number Windows gives a layout.
    #[derive(Debug, Clone, Copy)]
    struct Layout(isize);

    impl WindowsKeyLabels {
        /// Those of the layout `name`, as the registry calls it: `0000040A` is
        /// the Spanish one. The one in use does not change.
        pub fn of_layout(name: &str) -> Option<Self> {
            let name = HSTRING::from(name);
            // SAFETY: `name` is a string that ends in zero and outlives the call.
            let layout =
                unsafe { LoadKeyboardLayoutW(&name, ACTIVATE_KEYBOARD_LAYOUT_FLAGS(0)) }.ok()?;
            Some(Self(Some(Layout(layout.0 as isize))))
        }

        fn layout(self) -> HKL {
            match self.0 {
                Some(Layout(layout)) => HKL(layout as *mut _),
                None => {
                    // SAFETY: calls with integers and a window that may be
                    // gone, which gives the layout of this thread.
                    unsafe { GetKeyboardLayout(GetWindowThreadProcessId(focused(), None)) }
                }
            }
        }
    }

    /// The window that has the keys: that of WebView2, which is inside the one in
    /// front and of a thread of its own, with a layout of its own.
    fn focused() -> HWND {
        let mut info = GUITHREADINFO {
            cbSize: size_of::<GUITHREADINFO>() as u32,
            ..Default::default()
        };
        // SAFETY: `info` says its own size and outlives the call; the thread 0
        // is that of the window in front.
        match unsafe { GetGUIThreadInfo(0, &mut info) } {
            Ok(()) if !info.hwndFocus.is_invalid() => info.hwndFocus,
            // SAFETY: a call without arguments.
            _ => unsafe { GetForegroundWindow() },
        }
    }

    impl KeyLabels for WindowsKeyLabels {
        fn label(&self, code: ScanCode) -> Option<String> {
            let key = win_key(code).filter(|key| !key.extended)?;
            let layout = Some(self.layout());
            let scan = u32::from(key.scan);
            // Alone, with no other key down.
            let state = [0; 256];
            let mut typed = [0; 8];
            // SAFETY: calls with integers and a layout Windows gave; `state` has
            // the 256 keys, and `typed`, which says its own size, outlives them.
            let count = unsafe {
                let vk = MapVirtualKeyExW(scan, MAPVK_VSC_TO_VK_EX, layout);
                ToUnicodeEx(vk, scan, &state, &mut typed, LEAVES_THE_KEYBOARD, layout)
            };
            sign_of(count, &typed)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use plinth_application::ports::KeyLabels;
    use plinth_domain::ScanCode;

    /// The keys that type a sign and are not a letter or a digit.
    const SIGNS: [&str; 12] = [
        "-", "=", "[", "]", ";", "'", "`", "\\", ",", ".", "/", "iso",
    ];

    /// Has something written on every key: its own code.
    struct EveryKey;

    impl KeyLabels for EveryKey {
        fn label(&self, code: ScanCode) -> Option<String> {
            Some(format!("<{}>", code.get()))
        }
    }

    /// Only knows the key next to the `l`.
    struct OnlyOne;

    impl KeyLabels for OnlyOne {
        fn label(&self, code: ScanCode) -> Option<String> {
            (code.get() == 39).then(|| "ñ".to_string())
        }
    }

    #[test]
    fn without_a_keyboard_no_key_has_a_label() {
        assert_eq!(NoKeyLabels.label(ScanCode::new(39)), None);
        assert!(labels_of(&NoKeyLabels).is_empty());
    }

    #[test]
    fn only_the_keys_that_type_a_sign_are_labelled() {
        let labels = labels_of(&EveryKey);
        let mut expected: Vec<String> = ('a'..='z').map(String::from).collect();
        expected.extend(SIGNS.map(String::from));
        expected.sort();
        let names: Vec<String> = labels.keys().cloned().collect();
        assert_eq!(names, expected);
    }

    #[test]
    fn each_label_is_the_one_of_its_own_key() {
        let labels = labels_of(&EveryKey);
        for (name, code) in [
            ("q", 16),
            ("m", 50),
            (";", 39),
            ("`", 41),
            ("\\", 43),
            ("/", 53),
            ("iso", 86),
        ] {
            assert_eq!(labels[name], format!("<{code}>"), "`{name}`");
        }
    }

    #[test]
    fn a_key_without_a_label_is_left_out() {
        let labels = labels_of(&OnlyOne);
        assert_eq!(labels.len(), 1);
        assert_eq!(labels[";"], "ñ");
    }

    #[test]
    fn a_sign_comes_without_the_mark_of_a_dead_key() {
        assert_eq!(sign_of(1, &[0x00F1, 0]).as_deref(), Some("ñ"));
        assert_eq!(sign_of(1, &[0x0439, 0]).as_deref(), Some("й"));
        // What is after the sign is not of it.
        assert_eq!(sign_of(-1, &[0x00B4, 0x0061]).as_deref(), Some("´"));
        for (count, typed) in [(0, 0x0061), (1, 0x0D), (1, 0x20), (-1, 0)] {
            assert_eq!(sign_of(count, &[typed, 0]), None, "{count} of {typed:#x}");
        }
    }

    /// The labels of the layout `name`, in lower case: Windows gives some letters in capitals.
    #[cfg(windows)]
    fn labels_in(name: &str) -> BTreeMap<String, String> {
        let keys = WindowsKeyLabels::of_layout(name)
            .unwrap_or_else(|| panic!("Windows does not have the layout {name}"));
        labels_of(&keys)
            .into_iter()
            .map(|(key, label)| (key, label.to_lowercase()))
            .collect()
    }

    #[cfg(windows)]
    #[track_caller]
    fn assert_labels(layout: &str, expected: &[(&str, &str)]) {
        let labels = labels_in(layout);
        for (name, label) in expected {
            assert_eq!(
                labels.get(*name).map(String::as_str),
                Some(*label),
                "`{name}` in {layout}"
            );
        }
    }

    #[cfg(windows)]
    #[test]
    fn the_spanish_layout_says_its_letters() {
        assert_labels(
            "0000040A",
            &[
                (";", "ñ"),
                ("`", "º"),
                ("\\", "ç"),
                ("iso", "<"),
                ("m", "m"),
            ],
        );
    }

    #[cfg(windows)]
    #[test]
    fn a_dead_key_says_its_sign() {
        // The grave and the acute accents.
        assert_labels("0000040A", &[("[", "`"), ("'", "´")]);
    }

    #[cfg(windows)]
    #[test]
    fn each_layout_says_its_own() {
        assert_labels("00000409", &[(";", ";"), ("q", "q"), ("`", "`")]);
        assert_labels("0000040C", &[("q", "a"), ("a", "q"), (";", "m")]);
    }

    #[cfg(windows)]
    #[test]
    fn a_russian_layout_says_its_letters() {
        assert_labels(
            "00000419",
            &[("q", "й"), ("a", "ф"), (";", "ж"), ("`", "ё")],
        );
    }
}
