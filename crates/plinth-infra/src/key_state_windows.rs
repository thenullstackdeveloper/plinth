//! `KeyStateReader` over the Win32 `GetAsyncKeyState` API.
//!
//! `GetAsyncKeyState` tells whether a key is down now, whoever put it
//! there: the physical keyboard, Plinth's own `SendInput` or another
//! process. It needs no focus and no hook, so the panel, which never takes
//! the focus, can ask it.
//!
//! **Scancodes:** the API takes a virtual key, and `win_keys::key_read` says
//! which. A key of the main block (evdev codes 1 to 88, numerically the
//! Set-1 scancodes) is translated as before with
//! `MapVirtualKeyW(…, MAPVK_VSC_TO_VK)`, by the keyboard layout in use; a
//! left or right modifier reads as its generic virtual key (`VK_SHIFT`), down
//! while either of them is: a key reads up only when it surely is. A key of
//! the extended cluster (arrows, navigation keys) reads by its own fixed
//! virtual key (`VK_UP`), down while any of its keys is. A code `win_keys`
//! has no row for cannot be sent, and reads as down if it is ever asked.

use plinth_application::ports::KeyStateReader;
use plinth_domain::ScanCode;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, MapVirtualKeyW, MAPVK_VSC_TO_VK,
};

use crate::win_keys::{key_read, KeyRead};

/// Reads the keyboard through `GetAsyncKeyState`.
#[derive(Debug, Clone, Copy, Default)]
pub struct WindowsKeyState;

impl WindowsKeyState {
    pub fn new() -> Self {
        Self
    }
}

/// The virtual keys `key` reads by, or `None` if it has no row or the
/// layout has no virtual key for it.
fn virtual_keys(key: ScanCode) -> Option<Vec<i32>> {
    match key_read(key)? {
        KeyRead::ByLayout(scan) => {
            // SAFETY: a plain call with two integers; it reads no memory of ours.
            let vk = unsafe { MapVirtualKeyW(u32::from(scan), MAPVK_VSC_TO_VK) };
            let vk = i32::try_from(vk).ok().filter(|vk| *vk != 0)?;
            Some(vec![vk])
        }
        KeyRead::Fixed(vks) => Some(vks.into_iter().map(i32::from).collect()),
    }
}

impl KeyStateReader for WindowsKeyState {
    fn is_down(&self, key: ScanCode) -> bool {
        let Some(vks) = virtual_keys(key) else {
            return true;
        };
        vks.into_iter().any(|vk| {
            // SAFETY: a plain call with an integer; it reads no memory of ours.
            let state = unsafe { GetAsyncKeyState(vk) };
            // The most significant bit is set while the key is down.
            state < 0
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_key_without_a_row_reads_down() {
        assert_eq!(virtual_keys(ScanCode(200)), None);
        assert!(WindowsKeyState.is_down(ScanCode(200)));
        assert!(WindowsKeyState.is_down(ScanCode(0)));
    }

    #[test]
    fn an_extended_key_reads_by_its_fixed_virtual_key() {
        // evdev KEY_UP (103) is VK_UP (0x26) whatever the layout.
        assert_eq!(virtual_keys(ScanCode(103)), Some(vec![0x26]));
    }

    #[test]
    fn a_main_block_key_has_a_virtual_key() {
        // W (17) is 'W' (0x57) on every layout Windows ships with the
        // letter on that key; at least it has one.
        assert!(virtual_keys(ScanCode(17)).is_some_and(|vks| vks.len() == 1));
    }
}
