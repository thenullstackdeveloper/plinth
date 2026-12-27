//! How the system calls its displays: on Windows, the name each monitor gives
//! of itself (`ZeroMOD`), as *Settings > System > Display* shows it. Elsewhere
//! nothing is said, and the caller keeps the display's id.

use std::collections::BTreeMap;

use plinth_application::DisplayNames;

/// No names: the platforms Plinth does not ask.
#[derive(Default)]
pub struct NoDisplayNames;

impl DisplayNames for NoDisplayNames {
    fn names(&self) -> BTreeMap<String, String> {
        BTreeMap::new()
    }
}

#[cfg(target_os = "windows")]
pub use win::WindowsDisplayNames;

#[cfg(target_os = "windows")]
mod win {
    use std::collections::BTreeMap;
    use std::mem::size_of;

    use plinth_application::DisplayNames;
    use windows::Win32::Devices::Display::{
        DisplayConfigGetDeviceInfo, GetDisplayConfigBufferSizes, QueryDisplayConfig,
        DISPLAYCONFIG_DEVICE_INFO_GET_SOURCE_NAME, DISPLAYCONFIG_DEVICE_INFO_GET_TARGET_NAME,
        DISPLAYCONFIG_DEVICE_INFO_HEADER, DISPLAYCONFIG_MODE_INFO, DISPLAYCONFIG_PATH_INFO,
        DISPLAYCONFIG_SOURCE_DEVICE_NAME, DISPLAYCONFIG_TARGET_DEVICE_NAME, QDC_ONLY_ACTIVE_PATHS,
    };
    use windows::Win32::Foundation::{ERROR_INSUFFICIENT_BUFFER, ERROR_SUCCESS};

    /// How many times the paths are asked for when the displays change
    /// between asking how many there are and reading them.
    const TRIES: usize = 3;

    /// The names of the monitors Windows is showing something on.
    #[derive(Default)]
    pub struct WindowsDisplayNames;

    impl DisplayNames for WindowsDisplayNames {
        fn names(&self) -> BTreeMap<String, String> {
            let mut names = BTreeMap::new();
            for path in active_paths() {
                let (Some(id), Some(name)) = (source_id(&path), monitor_name(&path)) else {
                    continue;
                };
                // Two monitors that show the same are one display: the first
                // with a name gives it.
                names.entry(id).or_insert(name);
            }
            names
        }
    }

    /// The active paths, each from what Windows draws to the monitor that
    /// shows it; none if Windows does not say.
    fn active_paths() -> Vec<DISPLAYCONFIG_PATH_INFO> {
        for _ in 0..TRIES {
            let (mut paths, mut modes) = (0, 0);
            // SAFETY: both counts are ours and outlive the call.
            let sized = unsafe {
                GetDisplayConfigBufferSizes(QDC_ONLY_ACTIVE_PATHS, &mut paths, &mut modes)
            };
            if sized != ERROR_SUCCESS {
                return Vec::new();
            }
            let mut path_list = vec![DISPLAYCONFIG_PATH_INFO::default(); paths as usize];
            let mut mode_list = vec![DISPLAYCONFIG_MODE_INFO::default(); modes as usize];
            // SAFETY: each buffer holds as many elements as its count says,
            // and Windows writes no more; the topology is not asked for, as
            // these flags require.
            let read = unsafe {
                QueryDisplayConfig(
                    QDC_ONLY_ACTIVE_PATHS,
                    &mut paths,
                    path_list.as_mut_ptr(),
                    &mut modes,
                    mode_list.as_mut_ptr(),
                    None,
                )
            };
            if read == ERROR_SUCCESS {
                path_list.truncate(paths as usize);
                return path_list;
            }
            if read != ERROR_INSUFFICIENT_BUFFER {
                return Vec::new();
            }
        }
        Vec::new()
    }

    /// The id of the display `path` starts at: `\\.\DISPLAY2`.
    fn source_id(path: &DISPLAYCONFIG_PATH_INFO) -> Option<String> {
        let mut answer = DISPLAYCONFIG_SOURCE_DEVICE_NAME {
            header: DISPLAYCONFIG_DEVICE_INFO_HEADER {
                r#type: DISPLAYCONFIG_DEVICE_INFO_GET_SOURCE_NAME,
                size: size_of::<DISPLAYCONFIG_SOURCE_DEVICE_NAME>() as u32,
                adapterId: path.sourceInfo.adapterId,
                id: path.sourceInfo.id,
            },
            ..Default::default()
        };
        // SAFETY: the header is the first field of the structure its type
        // asks for, and `size` is that structure's: Windows writes inside it.
        let result = unsafe { DisplayConfigGetDeviceInfo((&raw mut answer).cast()) };
        (result == 0)
            .then(|| text(&answer.viewGdiDeviceName))
            .flatten()
    }

    /// The name of the monitor `path` ends at.
    fn monitor_name(path: &DISPLAYCONFIG_PATH_INFO) -> Option<String> {
        let mut answer = DISPLAYCONFIG_TARGET_DEVICE_NAME {
            header: DISPLAYCONFIG_DEVICE_INFO_HEADER {
                r#type: DISPLAYCONFIG_DEVICE_INFO_GET_TARGET_NAME,
                size: size_of::<DISPLAYCONFIG_TARGET_DEVICE_NAME>() as u32,
                adapterId: path.targetInfo.adapterId,
                id: path.targetInfo.id,
            },
            ..Default::default()
        };
        // SAFETY: as in `source_id`, with the structure of this type.
        let result = unsafe { DisplayConfigGetDeviceInfo((&raw mut answer).cast()) };
        (result == 0)
            .then(|| text(&answer.monitorFriendlyDeviceName))
            .flatten()
    }

    /// The text of `wide` up to its first zero, or none when it is blank.
    fn text(wide: &[u16]) -> Option<String> {
        let end = wide.iter().position(|&c| c == 0).unwrap_or(wide.len());
        let text = String::from_utf16_lossy(&wide[..end]);
        let text = text.trim();
        (!text.is_empty()).then(|| text.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use plinth_application::DisplayNames;

    #[test]
    fn no_display_names_gives_none() {
        assert!(NoDisplayNames.names().is_empty());
    }

    /// The displays of the desktop, as `EnumDisplayDevicesW` calls them: `\\.\DISPLAY1`.
    #[cfg(target_os = "windows")]
    fn system_displays() -> Vec<String> {
        use windows::core::PCWSTR;
        use windows::Win32::Graphics::Gdi::{
            EnumDisplayDevicesW, DISPLAY_DEVICEW, DISPLAY_DEVICE_ATTACHED_TO_DESKTOP,
        };

        let mut displays = Vec::new();
        for index in 0.. {
            let mut device = DISPLAY_DEVICEW {
                cb: size_of::<DISPLAY_DEVICEW>() as u32,
                ..Default::default()
            };
            // SAFETY: a null name asks for the adapters; `device` says its
            // size and outlives the call.
            if !unsafe { EnumDisplayDevicesW(PCWSTR::null(), index, &mut device, 0) }.as_bool() {
                break;
            }
            if (device.StateFlags & DISPLAY_DEVICE_ATTACHED_TO_DESKTOP).0 != 0 {
                let name = &device.DeviceName;
                let end = name.iter().position(|&c| c == 0).unwrap_or(name.len());
                displays.push(String::from_utf16_lossy(&name[..end]));
            }
        }
        displays
    }

    #[cfg(target_os = "windows")]
    #[test]
    fn every_name_is_of_a_display_of_the_system() {
        let displays = system_displays();
        assert!(!displays.is_empty(), "the desktop has a display");

        let names = WindowsDisplayNames.names();

        // A display may have no name, so which ones have it is only printed.
        eprintln!("displays {displays:?}; names {names:?}");
        for (id, name) in &names {
            assert!(displays.contains(id), "{id} is not one of {displays:?}");
            assert!(!name.trim().is_empty(), "{id} has an empty name");
        }
    }
}
