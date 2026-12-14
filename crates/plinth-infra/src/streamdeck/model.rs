//! A Stream Deck profile as [`read_profile`](super::read_profile) reads it:
//! its pages, their controllers and the actions on them. Only what the
//! translation looks at is kept; the rest of each file is ignored. Every
//! field of a state or of an action's `Settings` may be missing, since the
//! app leaves out what was never set.

use std::collections::BTreeMap;

use serde::Deserialize;
use serde_json::Value;

/// The system a profile was made on. Its shortcuts are read for it: `Cmd`
/// is the Windows key on Windows and becomes `Ctrl` elsewhere.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SdOs {
    Windows,
    MacOs,
}

/// A profile: its name, its format and the pages it holds.
#[derive(Debug, Clone, PartialEq)]
pub struct SdProfile {
    /// The format, as the root manifest writes it (`"2.0"`, `"3.0"`).
    pub version: String,
    /// The profile's `Name`; empty when it has none.
    pub name: String,
    pub os: SdOs,
    /// The device the profile was made for (`"20GBA9901"`); empty when the
    /// profile does not say.
    pub device_model: String,
    /// The pages of `Pages.Pages`, in order.
    pub pages: Vec<SdPage>,
    /// The page of `Pages.Default`, if the profile has it.
    pub default_page: Option<SdPage>,
    /// Every other page of the profile: the folders the buttons open.
    pub other_pages: Vec<SdPage>,
}

/// One page: its UUID in lower case, its name, its controllers and the
/// images their states use.
#[derive(Debug, Clone, PartialEq)]
pub struct SdPage {
    pub uuid: String,
    pub name: String,
    pub controllers: Vec<SdController>,
    /// The bytes of each image its states use, by the path a state writes
    /// (`Images/ABC.png`), read from next to the page's manifest. An image
    /// the archive does not have is not here.
    pub images: BTreeMap<String, Vec<u8>>,
}

/// The actions of one controller of a page: the keys (`"Keypad"`), the
/// dials (`"Encoder"`) or the touch strip (`"Neo"`).
#[derive(Debug, Clone, PartialEq)]
pub struct SdController {
    pub kind: String,
    /// The actions, sorted by row and then by column.
    pub actions: Vec<SdPlaced>,
}

/// An action and the cell it is on. The profile writes the cell as
/// `"col,row"`, the column first.
#[derive(Debug, Clone, PartialEq)]
pub struct SdPlaced {
    pub col: u8,
    pub row: u8,
    pub action: SdAction,
}

/// One action, with what the translation and the import report need.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct SdAction {
    /// What the action is (`com.elgato.streamdeck.system.hotkey`).
    #[serde(rename = "UUID", default)]
    pub uuid: Option<String>,
    /// Its name in the app (`"Hotkey"`).
    #[serde(rename = "Name", default)]
    pub name: Option<String>,
    /// The plugin it belongs to (`{Name, UUID, Version}`), as written.
    #[serde(rename = "Plugin", default)]
    pub plugin: Option<Value>,
    /// Its settings, as written.
    #[serde(rename = "Settings", default)]
    pub settings: Option<Value>,
    /// Its states: one, or two for a button that switches.
    #[serde(rename = "States", default)]
    pub states: Option<Vec<SdState>>,
    /// The actions of a multi action, as written.
    #[serde(rename = "Actions", default)]
    pub children: Option<Value>,
}

impl SdAction {
    /// The action's UUID, empty when it has none.
    pub fn uuid(&self) -> &str {
        self.uuid.as_deref().unwrap_or_default()
    }

    /// The action's name, empty when it has none.
    pub fn name(&self) -> &str {
        self.name.as_deref().unwrap_or_default()
    }

    /// Its first state, if it has one.
    pub fn first_state(&self) -> Option<&SdState> {
        self.states.as_ref().and_then(|states| states.first())
    }

    /// The four shortcut slots of a hotkey's `Settings.Hotkeys`; none when
    /// they are missing or not slots.
    pub fn hotkeys(&self) -> Vec<SdHotkey> {
        self.settings
            .as_ref()
            .and_then(|settings| settings.get("Hotkeys"))
            .and_then(|hotkeys| Vec::<SdHotkey>::deserialize(hotkeys).ok())
            .unwrap_or_default()
    }
}

/// One state of an action: how its button looks.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
pub struct SdState {
    #[serde(rename = "Title", default)]
    pub title: Option<String>,
    #[serde(rename = "ShowTitle", default)]
    pub show_title: Option<bool>,
    #[serde(rename = "TitleColor", default)]
    pub title_color: Option<String>,
    /// `Images/<ID>.png`, next to the page's manifest.
    #[serde(rename = "Image", default)]
    pub image: Option<String>,
}

/// One slot of a hotkey: the key, by Qt and by Windows, and its modifiers.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
pub struct SdHotkey {
    #[serde(rename = "KeyCmd", default)]
    pub key_cmd: Option<bool>,
    #[serde(rename = "KeyCtrl", default)]
    pub key_ctrl: Option<bool>,
    #[serde(rename = "KeyOption", default)]
    pub key_option: Option<bool>,
    #[serde(rename = "KeyShift", default)]
    pub key_shift: Option<bool>,
    /// The modifiers as bits: Shift 1, Ctrl 2, Option 4, Cmd 8.
    #[serde(rename = "KeyModifiers", default)]
    pub key_modifiers: Option<i64>,
    #[serde(rename = "NativeCode", default)]
    pub native_code: Option<i64>,
    /// The `Qt::Key` of the key.
    #[serde(rename = "QTKeyCode", default)]
    pub qt_key_code: Option<i64>,
    /// The Win32 virtual key, in a profile made on Windows.
    #[serde(rename = "VKeyCode", default)]
    pub v_key_code: Option<i64>,
}

/// `Qt::Key_unknown`: the key of an empty slot.
pub const QT_KEY_UNKNOWN: i64 = 0x01ff_ffff;

/// The `NativeCode` of an empty slot in a profile made on Windows; one
/// made on macOS writes `-1`.
pub const WINDOWS_EMPTY_NATIVE: i64 = 146;

impl SdHotkey {
    /// A slot with no key: `Qt::Key_unknown` (or none) and no virtual key.
    pub fn is_empty(&self) -> bool {
        matches!(self.qt_key_code, None | Some(QT_KEY_UNKNOWN))
            && matches!(self.v_key_code, None | Some(-1))
    }

    fn flag(field: Option<bool>, modifiers: Option<i64>, bit: i64) -> bool {
        field.unwrap_or(false) || modifiers.is_some_and(|m| m & bit != 0)
    }

    pub fn shift(&self) -> bool {
        Self::flag(self.key_shift, self.key_modifiers, 1)
    }

    pub fn ctrl(&self) -> bool {
        Self::flag(self.key_ctrl, self.key_modifiers, 2)
    }

    pub fn option(&self) -> bool {
        Self::flag(self.key_option, self.key_modifiers, 4)
    }

    pub fn cmd(&self) -> bool {
        Self::flag(self.key_cmd, self.key_modifiers, 8)
    }
}
