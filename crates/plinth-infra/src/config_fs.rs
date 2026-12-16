//! `ConfigStore` on the filesystem: JSON under `dirs::config_dir()`, which is
//! `$XDG_CONFIG_HOME` on Linux, `~/Library/Application Support` on macOS and
//! `%APPDATA%` on Windows.

use std::path::PathBuf;

use plinth_application::ports::{DisplayPrefs, KeySize, Layout, Motion};
use plinth_application::{ConfigError, ConfigStore, Prefs};
use plinth_domain::SidebarSide;
use serde::{Deserialize, Serialize};

/// Serializable mirror of `Prefs`. Keeps `serde` out of the application layer:
/// the domain↔disk mapping lives here.
#[derive(Serialize, Deserialize)]
struct PrefsDto {
    sidebar_side: String,
    last_template: Option<String>,
    /// Missing in a `prefs.json` from before the display settings: the
    /// default, the window on the primary display.
    #[serde(default)]
    monitor: Option<String>,
    #[serde(default)]
    full_screen: bool,
    /// `"small"`, `"medium"` or `"large"`. Missing in a `prefs.json` from
    /// before the key size, or unknown: `KeySize::default()`.
    #[serde(default)]
    key_size: String,
    /// `"fill"` or `"fixed"`. Missing in a `prefs.json` from before the
    /// layout, or unknown: `"fill"`, the default.
    #[serde(default)]
    layout: String,
    /// `"always"`, `"system"` or `"reduced"`. Missing in a `prefs.json` from
    /// before the motion setting, or unknown: `"always"`, the default.
    #[serde(default)]
    motion: String,
    /// Missing in a `prefs.json` from before the mouse guard: on.
    #[serde(default = "keep_mouse_off_default")]
    keep_mouse_off: bool,
}

/// The mouse is kept off the panel unless the user turns it off.
fn keep_mouse_off_default() -> bool {
    true
}

pub struct FsConfigStore {
    path: PathBuf,
}

impl FsConfigStore {
    pub fn new(path: PathBuf) -> Self {
        Self { path }
    }

    /// Default location: `dirs::config_dir()/plinth/prefs.json`.
    pub fn at_default_location() -> Result<Self, ConfigError> {
        let dir = dirs::config_dir()
            .ok_or_else(|| ConfigError("could not determine the config directory".into()))?;
        Ok(Self::new(dir.join("plinth").join("prefs.json")))
    }
}

fn side_to_str(side: SidebarSide) -> &'static str {
    match side {
        SidebarSide::Left => "left",
        SidebarSide::Right => "right",
    }
}

fn key_size_to_str(key: KeySize) -> &'static str {
    match key {
        KeySize::Small => "small",
        KeySize::Medium => "medium",
        KeySize::Large => "large",
    }
}

/// An unknown name is the default, so a newer or edited `prefs.json` still
/// opens the panel.
fn key_size_from_str(s: &str) -> KeySize {
    match s {
        "small" => KeySize::Small,
        "medium" => KeySize::Medium,
        "large" => KeySize::Large,
        _ => KeySize::default(),
    }
}

fn layout_to_str(layout: Layout) -> &'static str {
    match layout {
        Layout::Fill => "fill",
        Layout::FixedKeys => "fixed",
    }
}

/// An unknown name is the default, as for the key size.
fn layout_from_str(s: &str) -> Layout {
    match s {
        "fill" => Layout::Fill,
        "fixed" => Layout::FixedKeys,
        _ => Layout::default(),
    }
}

fn motion_to_str(motion: Motion) -> &'static str {
    match motion {
        Motion::Always => "always",
        Motion::System => "system",
        Motion::Reduced => "reduced",
    }
}

/// An unknown name is the default, as for the layout: the panel animates.
fn motion_from_str(s: &str) -> Motion {
    match s {
        "always" => Motion::Always,
        "system" => Motion::System,
        "reduced" => Motion::Reduced,
        _ => Motion::default(),
    }
}

fn side_from_str(s: &str) -> Result<SidebarSide, ConfigError> {
    match s {
        "left" => Ok(SidebarSide::Left),
        "right" => Ok(SidebarSide::Right),
        other => Err(ConfigError(format!("invalid sidebar side: {other}"))),
    }
}

impl ConfigStore for FsConfigStore {
    fn load(&self) -> Result<Prefs, ConfigError> {
        let data = std::fs::read_to_string(&self.path).map_err(|e| ConfigError(e.to_string()))?;
        let dto: PrefsDto = serde_json::from_str(&data).map_err(|e| ConfigError(e.to_string()))?;
        Ok(Prefs {
            sidebar_side: side_from_str(&dto.sidebar_side)?,
            last_template: dto.last_template,
            display: DisplayPrefs {
                monitor: dto.monitor,
                full_screen: dto.full_screen,
            },
            key_size: key_size_from_str(&dto.key_size),
            layout: layout_from_str(&dto.layout),
            motion: motion_from_str(&dto.motion),
            keep_mouse_off: dto.keep_mouse_off,
        })
    }

    fn save(&self, prefs: &Prefs) -> Result<(), ConfigError> {
        if let Some(parent) = self.path.parent() {
            std::fs::create_dir_all(parent).map_err(|e| ConfigError(e.to_string()))?;
        }
        let dto = PrefsDto {
            sidebar_side: side_to_str(prefs.sidebar_side).to_string(),
            last_template: prefs.last_template.clone(),
            monitor: prefs.display.monitor.clone(),
            full_screen: prefs.display.full_screen,
            key_size: key_size_to_str(prefs.key_size).to_string(),
            layout: layout_to_str(prefs.layout).to_string(),
            motion: motion_to_str(prefs.motion).to_string(),
            keep_mouse_off: prefs.keep_mouse_off,
        };
        let data = serde_json::to_string_pretty(&dto).map_err(|e| ConfigError(e.to_string()))?;
        std::fs::write(&self.path, data).map_err(|e| ConfigError(e.to_string()))?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip() {
        let mut path = std::env::temp_dir();
        path.push(format!("plinth-test-{}", std::process::id()));
        path.push("prefs.json");
        let store = FsConfigStore::new(path.clone());

        let prefs = Prefs {
            sidebar_side: SidebarSide::Left,
            last_template: Some("sc_combat.yaml".into()),
            display: DisplayPrefs::default(),
            key_size: KeySize::default(),
            layout: Layout::default(),
            motion: Motion::default(),
            keep_mouse_off: true,
        };
        store.save(&prefs).unwrap();
        let loaded = store.load().unwrap();
        assert_eq!(loaded, prefs);

        let _ = std::fs::remove_dir_all(path.parent().unwrap());
    }

    /// A store on `prefs.json` in a folder of its own for `test`.
    fn store_for(test: &str) -> (PathBuf, FsConfigStore) {
        let dir = std::env::temp_dir().join(format!("plinth-{test}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let store = FsConfigStore::new(dir.join("prefs.json"));
        (dir, store)
    }

    #[test]
    fn display_prefs_roundtrip() {
        let (dir, store) = store_for("display-roundtrip");
        let prefs = Prefs {
            sidebar_side: SidebarSide::Right,
            last_template: Some("mine.yaml".into()),
            display: DisplayPrefs {
                monitor: Some(r"\\.\DISPLAY2".into()),
                full_screen: true,
            },
            key_size: KeySize::default(),
            layout: Layout::default(),
            motion: Motion::default(),
            keep_mouse_off: true,
        };

        store.save(&prefs).unwrap();

        assert_eq!(store.load().ok(), Some(prefs));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn old_prefs_without_display_load_with_defaults() {
        let (dir, store) = store_for("old-prefs");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            dir.join("prefs.json"),
            r#"{ "sidebar_side": "left", "last_template": "mine.yaml" }"#,
        )
        .unwrap();

        assert_eq!(
            store.load().ok(),
            Some(Prefs {
                sidebar_side: SidebarSide::Left,
                last_template: Some("mine.yaml".into()),
                display: DisplayPrefs::default(),
                key_size: KeySize::default(),
                layout: Layout::default(),
                motion: Motion::default(),
                keep_mouse_off: true,
            })
        );
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn key_size_roundtrip() {
        let (dir, store) = store_for("key-size-roundtrip");
        let prefs = Prefs {
            sidebar_side: SidebarSide::Right,
            last_template: None,
            display: DisplayPrefs::default(),
            key_size: KeySize::Large,
            layout: Layout::default(),
            motion: Motion::default(),
            keep_mouse_off: true,
        };

        store.save(&prefs).unwrap();

        assert_eq!(store.load().ok(), Some(prefs));
        let saved = std::fs::read_to_string(dir.join("prefs.json")).unwrap();
        assert!(saved.contains(r#""key_size": "large""#), "{saved}");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn old_prefs_without_key_size_load_as_small() {
        let (dir, store) = store_for("old-key-size");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("prefs.json");
        std::fs::write(
            &path,
            r#"{ "sidebar_side": "left", "last_template": null }"#,
        )
        .unwrap();
        assert_eq!(store.load().unwrap().key_size, KeySize::Small);
        // One this version does not know is the default too.
        std::fs::write(
            &path,
            r#"{ "sidebar_side": "left", "last_template": null, "key_size": "huge" }"#,
        )
        .unwrap();
        assert_eq!(store.load().unwrap().key_size, KeySize::Small);
        // The ones it knows: a saved `medium` keeps its keys.
        for (name, key) in [
            ("small", KeySize::Small),
            ("medium", KeySize::Medium),
            ("large", KeySize::Large),
        ] {
            std::fs::write(
                &path,
                format!(
                    r#"{{ "sidebar_side": "left", "last_template": null, "key_size": "{name}" }}"#
                ),
            )
            .unwrap();
            assert_eq!(store.load().unwrap().key_size, key, "{name}");
        }
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn layout_roundtrip() {
        let (dir, store) = store_for("layout-roundtrip");
        let prefs = Prefs {
            sidebar_side: SidebarSide::Left,
            last_template: None,
            display: DisplayPrefs::default(),
            key_size: KeySize::Medium,
            layout: Layout::FixedKeys,
            motion: Motion::default(),
            keep_mouse_off: true,
        };

        store.save(&prefs).unwrap();

        assert_eq!(store.load().ok(), Some(prefs));
        let saved = std::fs::read_to_string(dir.join("prefs.json")).unwrap();
        assert!(saved.contains(r#""layout": "fixed""#), "{saved}");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn old_prefs_without_layout_load_as_fill() {
        let (dir, store) = store_for("old-layout");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("prefs.json");
        std::fs::write(
            &path,
            r#"{ "sidebar_side": "left", "last_template": null, "key_size": "medium" }"#,
        )
        .unwrap();
        assert_eq!(store.load().unwrap().layout, Layout::Fill);
        // One this version does not know is the default too.
        std::fs::write(
            &path,
            r#"{ "sidebar_side": "left", "last_template": null, "layout": "tiles" }"#,
        )
        .unwrap();
        assert_eq!(store.load().unwrap().layout, Layout::Fill);
        // The ones it knows.
        for (name, layout) in [("fill", Layout::Fill), ("fixed", Layout::FixedKeys)] {
            std::fs::write(
                &path,
                format!(
                    r#"{{ "sidebar_side": "left", "last_template": null, "layout": "{name}" }}"#
                ),
            )
            .unwrap();
            assert_eq!(store.load().unwrap().layout, layout, "{name}");
        }
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn motion_roundtrip() {
        let (dir, store) = store_for("motion-roundtrip");
        for (motion, name) in [(Motion::System, "system"), (Motion::Reduced, "reduced")] {
            let prefs = Prefs {
                sidebar_side: SidebarSide::Left,
                last_template: None,
                display: DisplayPrefs::default(),
                key_size: KeySize::default(),
                layout: Layout::default(),
                motion,
                keep_mouse_off: true,
            };

            store.save(&prefs).unwrap();

            assert_eq!(store.load().ok(), Some(prefs), "{name}");
            let saved = std::fs::read_to_string(dir.join("prefs.json")).unwrap();
            assert!(saved.contains(&format!(r#""motion": "{name}""#)), "{saved}");
        }
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn an_unknown_or_missing_motion_always_animates() {
        let (dir, store) = store_for("old-motion");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("prefs.json");
        std::fs::write(
            &path,
            r#"{ "sidebar_side": "left", "last_template": null, "layout": "fixed" }"#,
        )
        .unwrap();
        assert_eq!(store.load().unwrap().motion, Motion::Always);
        // One this version does not know is the default too.
        std::fs::write(
            &path,
            r#"{ "sidebar_side": "left", "last_template": null, "motion": "fast" }"#,
        )
        .unwrap();
        assert_eq!(store.load().unwrap().motion, Motion::Always);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_prefs_file_without_the_mouse_setting_keeps_the_mouse_off() {
        let (dir, store) = store_for("old-mouse");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            dir.join("prefs.json"),
            r#"{ "sidebar_side": "left", "last_template": null, "motion": "reduced" }"#,
        )
        .unwrap();

        assert!(store.load().unwrap().keep_mouse_off);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn the_mouse_setting_round_trips() {
        let (dir, store) = store_for("mouse-roundtrip");
        let prefs = Prefs {
            sidebar_side: SidebarSide::Left,
            last_template: None,
            display: DisplayPrefs::default(),
            key_size: KeySize::default(),
            layout: Layout::default(),
            motion: Motion::default(),
            keep_mouse_off: false,
        };

        store.save(&prefs).unwrap();

        assert_eq!(store.load().ok(), Some(prefs));
        let saved = std::fs::read_to_string(dir.join("prefs.json")).unwrap();
        assert!(saved.contains(r#""keep_mouse_off": false"#), "{saved}");
        let _ = std::fs::remove_dir_all(dir);
    }
}
