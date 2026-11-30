//! `ConfigStore` on the filesystem: JSON under `dirs::config_dir()`, which is
//! `$XDG_CONFIG_HOME` on Linux, `~/Library/Application Support` on macOS and
//! `%APPDATA%` on Windows.

use std::path::PathBuf;

use plinth_application::ports::DisplayPrefs;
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
            })
        );
        let _ = std::fs::remove_dir_all(dir);
    }
}
