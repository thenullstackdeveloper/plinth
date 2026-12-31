//! Which panel is which: the one of this computer, and those of the devices.

use plinth_domain::SidebarSide;

use crate::ports::{KeySize, Layout, Motion};

/// The id of a device: 16 bytes, in lowercase hexadecimal.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct DeviceId(String);

impl DeviceId {
    /// `None` if `raw` is not 16 bytes in lowercase hexadecimal.
    pub fn new(raw: &str) -> Option<Self> {
        let is_hex = |byte: u8| matches!(byte, b'0'..=b'9' | b'a'..=b'f');
        (raw.len() == 32 && raw.bytes().all(is_hex)).then(|| Self(raw.to_string()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// Whose panel it is.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum PanelId {
    /// The one of this computer.
    Screen,
    Device(DeviceId),
}

/// Where the sidebar goes on a device held upright.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum UprightBar {
    #[default]
    Bottom,
    Top,
}

/// What the user chose for the panel of a device.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DevicePrefs {
    /// The key of its template; `None` is the one compiled into Plinth, as in the
    /// panel of this computer.
    pub template: Option<String>,
    /// Whether its template changes with the application in use.
    pub follows_apps: bool,
    pub sidebar_side: SidebarSide,
    pub upright_bar: UprightBar,
    pub layout: Layout,
    pub key_size: KeySize,
    pub motion: Motion,
}

impl Default for DevicePrefs {
    /// It moves as its own system asks, unlike the panel of this computer.
    fn default() -> Self {
        Self {
            template: None,
            follows_apps: false,
            sidebar_side: SidebarSide::Right,
            upright_bar: UprightBar::default(),
            layout: Layout::default(),
            key_size: KeySize::default(),
            motion: Motion::System,
        }
    }
}

/// A device that was paired.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Device {
    pub id: DeviceId,
    pub name: String,
    pub model: String,
    pub os: String,
    pub token_hash: [u8; 32],
    /// In Unix seconds, as `last_seen`.
    pub paired_at: u64,
    pub last_seen: u64,
    pub prefs: DevicePrefs,
}

/// What Plinth keeps of the devices.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Devices {
    /// Whether they may connect.
    pub on: bool,
    pub port: u16,
    pub pc_id: String,
    pub public_networks: bool,
    pub paired: Vec<Device>,
}

/// The port they connect to, unless the user says another.
const DEFAULT_PORT: u16 = 47821;

impl Default for Devices {
    fn default() -> Self {
        Self {
            on: false,
            port: DEFAULT_PORT,
            pc_id: String::new(),
            public_networks: false,
            paired: Vec::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_device_does_not_follow_the_applications() {
        let new = DevicePrefs::default();
        assert!(!new.follows_apps);
        assert_eq!(new.template, None);
    }

    /// The panel of this computer moves whatever its system says.
    #[test]
    fn a_new_device_follows_the_motion_of_its_system() {
        assert_eq!(DevicePrefs::default().motion, Motion::System);
        assert_eq!(Motion::default(), Motion::Always);
    }

    #[test]
    fn a_new_device_has_its_bar_and_its_keys_as_the_screen() {
        let new = DevicePrefs::default();
        assert_eq!(new.sidebar_side, SidebarSide::Right);
        assert_eq!(new.upright_bar, UprightBar::Bottom);
        assert_eq!((new.layout, new.key_size), (Layout::Fill, KeySize::Small));
    }

    #[test]
    fn the_devices_are_off_until_the_user_turns_them_on() {
        let none = Devices {
            on: false,
            port: 47821,
            pc_id: String::new(),
            public_networks: false,
            paired: Vec::new(),
        };
        assert_eq!(Devices::default(), none);
    }

    #[test]
    fn a_device_id_is_sixteen_bytes_in_hexadecimal() {
        let raw = "00112233445566778899aabbccddeeff";
        assert_eq!(DeviceId::new(raw).expect("it is one").as_str(), raw);

        for not_one in [
            "",
            "00112233445566778899aabbccddeef",
            "00112233445566778899aabbccddeeff0",
            // The same bytes written in two ways would be two devices.
            "00112233445566778899AABBCCDDEEFF",
            "00112233445566778899aabbccddeefg",
            " 0112233445566778899aabbccddeeff",
            "+0112233445566778899aabbccddeeff",
            // 32 bytes, and not 32 characters.
            "00112233445566778899aabbccddeeñ",
        ] {
            assert_eq!(DeviceId::new(not_one), None, "`{not_one}`");
        }
    }
}
