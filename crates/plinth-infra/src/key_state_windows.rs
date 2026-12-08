//! `KeyStateReader` over the Win32 `GetAsyncKeyState` API.
//!
//! `GetAsyncKeyState` tells whether a key is down now, whoever put it
//! there: the physical keyboard, Plinth's own `SendInput` or another
//! process. It needs no focus and no hook, so the panel, which never takes
//! the focus, can ask it.
//!
//! **Scancodes:** the API takes a virtual key, so the scancode is first
//! translated with `MapVirtualKeyW(…, MAPVK_VSC_TO_VK)`, by the keyboard
//! layout in use. A left or right modifier reads as its generic virtual key
//! (`VK_SHIFT`), down while either of them is: a key reads up only when it
//! surely is. As in `input_windows`, only the main block (evdev codes 1 to
//! 88, numerically the Set-1 scancodes) is translated: an E0-prefixed key of
//! the extended cluster cannot be held, since `SendInput` refuses to send
//! it, and reads as down if it is ever asked.

use plinth_application::ports::KeyStateReader;
use plinth_domain::ScanCode;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, MapVirtualKeyW, MAPVK_VSC_TO_VK,
};

/// Reads the keyboard through `GetAsyncKeyState`.
#[derive(Debug, Clone, Copy, Default)]
pub struct WindowsKeyState;

impl WindowsKeyState {
    pub fn new() -> Self {
        Self
    }
}

/// evdev codes above this belong to the extended cluster, which
/// `input_windows` does not translate either.
const MAX_PASSTHROUGH_CODE: u16 = 88;

/// The virtual key of `key`, or `None` if it is outside the main block or
/// the layout has none for it.
fn virtual_key(key: ScanCode) -> Option<i32> {
    let code = key.get();
    if code == 0 || code > MAX_PASSTHROUGH_CODE {
        return None;
    }
    // SAFETY: a plain call with two integers; it reads no memory of ours.
    let vk = unsafe { MapVirtualKeyW(u32::from(code), MAPVK_VSC_TO_VK) };
    i32::try_from(vk).ok().filter(|vk| *vk != 0)
}

impl KeyStateReader for WindowsKeyState {
    fn is_down(&self, key: ScanCode) -> bool {
        let Some(vk) = virtual_key(key) else {
            return true;
        };
        // SAFETY: a plain call with an integer; it reads no memory of ours.
        let state = unsafe { GetAsyncKeyState(vk) };
        // The most significant bit is set while the key is down.
        state < 0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_untranslated_key_reads_down() {
        // evdev KEY_UP (103) is an extended key on Windows.
        assert_eq!(virtual_key(ScanCode(103)), None);
        assert!(WindowsKeyState.is_down(ScanCode(103)));
        assert!(WindowsKeyState.is_down(ScanCode(0)));
    }

    #[test]
    fn a_main_block_key_has_a_virtual_key() {
        // W (17) is 'W' (0x57) on every layout Windows ships with the
        // letter on that key; at least it has one.
        assert!(virtual_key(ScanCode(17)).is_some());
    }
}
