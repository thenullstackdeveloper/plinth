//! `ConfigStore` on the filesystem: the JSON `prefs.json` of a [`DataDir`].

use std::path::PathBuf;

use plinth_application::ports::{DisplayPrefs, KeySize, Layout, Motion, MovingPictures};
use plinth_application::{ConfigStore, Prefs, StoreError, StoreProblem};
use plinth_domain::{LanguageTag, SidebarSide};
use serde::{Deserialize, Serialize};

use crate::data_dir::DataDir;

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
    /// `"quality"`, `"balanced"` or `"performance"`. Missing in a `prefs.json`
    /// from before the moving pictures setting, or unknown: the default.
    #[serde(default)]
    moving_pictures: String,
    /// Missing in a `prefs.json` from before the mouse guard: on.
    #[serde(default = "on")]
    keep_mouse_off: bool,
    /// Missing in a `prefs.json` from before the window guard: on.
    #[serde(default = "on")]
    keep_windows_off: bool,
    /// Missing in a `prefs.json` from before the panel could be taken off this
    /// computer: on.
    #[serde(default = "on")]
    panel_on_screen: bool,
    /// `"es"`. Missing in a `prefs.json` from before the language setting,
    /// `null` or anything that is not a language: the system's.
    #[serde(default)]
    language: serde_json::Value,
}

/// The panel is shown, and the mouse and the windows are kept off it, unless the
/// user says otherwise.
fn on() -> bool {
    true
}

pub struct FsConfigStore {
    path: PathBuf,
}

impl FsConfigStore {
    pub fn new(path: PathBuf) -> Self {
        Self { path }
    }

    /// The `prefs.json` of `data`.
    pub fn in_dir(data: &DataDir) -> Self {
        Self::new(data.path().join(PREFS_FILE))
    }
}

/// The name of the file.
const PREFS_FILE: &str = "prefs.json";

/// What is wrong with it.
fn problem(problem: StoreProblem) -> StoreError {
    StoreError {
        file: PREFS_FILE,
        problem,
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

fn moving_pictures_to_str(moving: MovingPictures) -> &'static str {
    match moving {
        MovingPictures::Quality => "quality",
        MovingPictures::Balanced => "balanced",
        MovingPictures::Performance => "performance",
    }
}

/// An unknown name is the default, as for the motion.
fn moving_pictures_from_str(s: &str) -> MovingPictures {
    match s {
        "quality" => MovingPictures::Quality,
        "balanced" => MovingPictures::Balanced,
        "performance" => MovingPictures::Performance,
        _ => MovingPictures::default(),
    }
}

fn side_from_str(s: &str) -> Result<SidebarSide, StoreError> {
    match s {
        "left" => Ok(SidebarSide::Left),
        "right" => Ok(SidebarSide::Right),
        other => Err(problem(StoreProblem::NotValid(format!(
            "invalid sidebar side: {other}"
        )))),
    }
}

impl ConfigStore for FsConfigStore {
    fn load(&self) -> Result<Prefs, StoreError> {
        let data = std::fs::read_to_string(&self.path)
            .map_err(|e| problem(StoreProblem::Unreadable(e.to_string())))?;
        let dto: PrefsDto = serde_json::from_str(&data)
            .map_err(|e| problem(StoreProblem::NotValid(e.to_string())))?;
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
            moving_pictures: moving_pictures_from_str(&dto.moving_pictures),
            keep_mouse_off: dto.keep_mouse_off,
            keep_windows_off: dto.keep_windows_off,
            panel_on_screen: dto.panel_on_screen,
            upright_bar: plinth_application::UprightBar::default(),
            language: dto
                .language
                .as_str()
                .and_then(|tag| LanguageTag::parse(tag).ok()),
        })
    }

    fn save(&self, prefs: &Prefs) -> Result<(), StoreError> {
        let failed = |e: std::io::Error| problem(StoreProblem::NotWritten(e.to_string()));
        if let Some(parent) = self.path.parent() {
            std::fs::create_dir_all(parent).map_err(failed)?;
        }
        let dto = PrefsDto {
            sidebar_side: side_to_str(prefs.sidebar_side).to_string(),
            last_template: prefs.last_template.clone(),
            monitor: prefs.display.monitor.clone(),
            full_screen: prefs.display.full_screen,
            key_size: key_size_to_str(prefs.key_size).to_string(),
            layout: layout_to_str(prefs.layout).to_string(),
            motion: motion_to_str(prefs.motion).to_string(),
            moving_pictures: moving_pictures_to_str(prefs.moving_pictures).to_string(),
            keep_mouse_off: prefs.keep_mouse_off,
            keep_windows_off: prefs.keep_windows_off,
            panel_on_screen: prefs.panel_on_screen,
            language: prefs.language.as_ref().map(LanguageTag::as_str).into(),
        };
        let data = serde_json::to_string_pretty(&dto).map_err(|e| failed(e.into()))?;
        std::fs::write(&self.path, data).map_err(failed)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use plinth_domain::LanguageTag;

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
            moving_pictures: MovingPictures::default(),
            keep_mouse_off: true,
            keep_windows_off: true,
            panel_on_screen: true,
            upright_bar: plinth_application::UprightBar::default(),
            language: None,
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
    fn preferences_that_cannot_be_read_say_which_file_and_why() {
        let (dir, store) = store_for("unreadable-prefs");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("prefs.json");
        let why = || store.load().unwrap_err().to_string();

        let system = std::fs::read_to_string(&path).unwrap_err();
        assert_eq!(why(), format!("prefs.json cannot be read: {system}"));

        for (text, says) in [
            ("{ not json", "line 1 column"),
            (r#"{ "sidebar_side": "up", "last_template": null }"#, "up"),
        ] {
            std::fs::write(&path, text).unwrap();
            let why = why();
            assert!(
                why.starts_with("prefs.json is not valid: ") && why.contains(says),
                "{text}: {why}"
            );
        }
        let _ = std::fs::remove_dir_all(dir);
    }

    /// The bar of a device held upright is of `devices.json`.
    #[test]
    fn the_bar_of_a_device_is_not_kept_with_the_preferences_of_this_computer() {
        let (dir, store) = store_for("upright-bar");
        let mut prefs = in_language(None);
        prefs.upright_bar = plinth_application::UprightBar::Top;
        store.save(&prefs).unwrap();
        let text = std::fs::read_to_string(dir.join("prefs.json")).unwrap();
        assert!(!text.contains("bar\""), "{text}");
        let read = store.load().unwrap().upright_bar;
        assert_eq!(read, plinth_application::UprightBar::Bottom);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn preferences_that_cannot_be_written_say_which_file_and_why() {
        let (dir, store) = store_for("unwritable-prefs");
        let path = dir.join("prefs.json");
        std::fs::create_dir_all(&path).unwrap();
        let system = std::fs::write(&path, "").unwrap_err();
        let prefs = Prefs {
            sidebar_side: SidebarSide::Right,
            last_template: None,
            display: DisplayPrefs::default(),
            key_size: KeySize::default(),
            layout: Layout::default(),
            motion: Motion::default(),
            moving_pictures: MovingPictures::default(),
            keep_mouse_off: true,
            keep_windows_off: true,
            panel_on_screen: true,
            upright_bar: plinth_application::UprightBar::default(),
            language: None,
        };
        assert_eq!(
            store.save(&prefs).map_err(|e| e.to_string()),
            Err(format!("prefs.json could not be written: {system}"))
        );
        let _ = std::fs::remove_dir_all(dir);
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
            moving_pictures: MovingPictures::default(),
            keep_mouse_off: true,
            keep_windows_off: true,
            panel_on_screen: true,
            upright_bar: plinth_application::UprightBar::default(),
            language: None,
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
                moving_pictures: MovingPictures::default(),
                keep_mouse_off: true,
                keep_windows_off: true,
                panel_on_screen: true,
                upright_bar: plinth_application::UprightBar::default(),
                language: None,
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
            moving_pictures: MovingPictures::default(),
            keep_mouse_off: true,
            keep_windows_off: true,
            panel_on_screen: true,
            upright_bar: plinth_application::UprightBar::default(),
            language: None,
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
            moving_pictures: MovingPictures::default(),
            keep_mouse_off: true,
            keep_windows_off: true,
            panel_on_screen: true,
            upright_bar: plinth_application::UprightBar::default(),
            language: None,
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
                moving_pictures: MovingPictures::default(),
                keep_mouse_off: true,
                keep_windows_off: true,
                panel_on_screen: true,
                upright_bar: plinth_application::UprightBar::default(),
                language: None,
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
    fn the_moving_pictures_round_trip() {
        let (dir, store) = store_for("pictures-roundtrip");
        for (moving_pictures, name) in [
            (MovingPictures::Quality, "quality"),
            (MovingPictures::Balanced, "balanced"),
            (MovingPictures::Performance, "performance"),
        ] {
            let prefs = Prefs {
                moving_pictures,
                ..in_language(None)
            };

            store.save(&prefs).unwrap();

            assert_eq!(store.load().ok(), Some(prefs), "{name}");
            let text = std::fs::read_to_string(dir.join("prefs.json")).unwrap();
            let saved: serde_json::Value = serde_json::from_str(&text).unwrap();
            assert_eq!(saved["moving_pictures"], name, "{text}");
        }
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn unknown_or_missing_moving_pictures_are_the_default() {
        let (dir, store) = store_for("old-pictures");
        std::fs::create_dir_all(&dir).unwrap();
        let read = |choice: &str| {
            let text = format!(
                r#"{{ "sidebar_side": "left", "last_template": null, "motion": "reduced"{choice} }}"#
            );
            std::fs::write(dir.join("prefs.json"), text).unwrap();
            let prefs = store.load().unwrap();
            // The motion is another choice.
            assert_eq!(prefs.motion, Motion::Reduced, "{choice}");
            prefs.moving_pictures
        };
        // One that is known, so the others are not the default for another reason.
        assert_eq!(
            read(r#", "moving_pictures": "performance""#),
            MovingPictures::Performance
        );
        for choice in [
            "",
            r#", "moving_pictures": "fast""#,
            r#", "moving_pictures": "Balanced""#,
        ] {
            assert_eq!(read(choice), MovingPictures::default(), "{choice}");
        }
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
            moving_pictures: MovingPictures::default(),
            keep_mouse_off: false,
            keep_windows_off: false,
            panel_on_screen: true,
            upright_bar: plinth_application::UprightBar::default(),
            language: None,
        };

        store.save(&prefs).unwrap();

        assert_eq!(store.load().ok(), Some(prefs));
        let saved = std::fs::read_to_string(dir.join("prefs.json")).unwrap();
        assert!(saved.contains(r#""keep_mouse_off": false"#), "{saved}");
        let _ = std::fs::remove_dir_all(dir);
    }

    /// What `text`, read and written back as a `prefs.json`, says of `key`.
    fn written_back(name: &str, text: &str, key: &str) -> serde_json::Value {
        let (dir, store) = store_for(name);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("prefs.json"), text).unwrap();

        store.save(&store.load().unwrap()).unwrap();

        let saved = std::fs::read_to_string(dir.join("prefs.json")).unwrap();
        let _ = std::fs::remove_dir_all(dir);
        serde_json::from_str::<serde_json::Value>(&saved).unwrap()[key].clone()
    }

    /// The same of keeping the windows off the panel.
    fn windows_off_after(name: &str, text: &str) -> serde_json::Value {
        written_back(name, text, "keep_windows_off")
    }

    #[test]
    fn a_prefs_file_without_the_windows_setting_keeps_the_windows_off() {
        // Also with the mouse let in: they are two choices.
        let text = r#"{ "sidebar_side": "left", "last_template": null, "keep_mouse_off": false }"#;
        assert_eq!(windows_off_after("old-windows", text), true);
    }

    #[test]
    fn the_windows_setting_round_trips() {
        for on in [false, true] {
            let text = format!(
                r#"{{ "sidebar_side": "left", "last_template": null, "keep_windows_off": {on} }}"#
            );
            assert_eq!(windows_off_after(&format!("windows-{on}"), &text), on);
        }
    }

    #[test]
    fn old_prefs_show_the_panel() {
        let (dir, store) = store_for("old-on-screen");
        std::fs::create_dir_all(&dir).unwrap();
        // Also with the mouse and the windows let in: each is its own choice.
        let others = r#""sidebar_side": "left", "last_template": null, "keep_mouse_off": false, "keep_windows_off": false"#;
        for (choice, on) in [
            ("", true),
            (r#", "panel_on_screen": true"#, true),
            (r#", "panel_on_screen": false"#, false),
        ] {
            let text = format!("{{ {others}{choice} }}");
            std::fs::write(dir.join("prefs.json"), &text).unwrap();
            assert_eq!(store.load().unwrap().panel_on_screen, on, "{text}");
            assert_eq!(
                written_back("on-screen-written", &text, "panel_on_screen"),
                on,
                "{text}"
            );
        }
        let _ = std::fs::remove_dir_all(dir);
    }

    /// The preferences of a first launch, with `language` chosen.
    fn in_language(language: Option<&str>) -> Prefs {
        Prefs {
            sidebar_side: SidebarSide::Left,
            last_template: Some("mine.yaml".into()),
            display: DisplayPrefs::default(),
            key_size: KeySize::Large,
            layout: Layout::FixedKeys,
            motion: Motion::Reduced,
            moving_pictures: MovingPictures::default(),
            keep_mouse_off: false,
            keep_windows_off: true,
            panel_on_screen: true,
            upright_bar: plinth_application::UprightBar::default(),
            language: language.map(|tag| LanguageTag::parse(tag).unwrap()),
        }
    }

    #[test]
    fn the_language_round_trips() {
        let (dir, store) = store_for("language-roundtrip");
        for (tag, written) in [
            (Some("es"), serde_json::json!("es")),
            (Some("pt-BR"), serde_json::json!("pt-BR")),
            (Some("zh-Hans"), serde_json::json!("zh-Hans")),
            (None, serde_json::Value::Null),
        ] {
            store.save(&in_language(tag)).unwrap();

            assert_eq!(store.load().ok(), Some(in_language(tag)), "{tag:?}");
            let text = std::fs::read_to_string(dir.join("prefs.json")).unwrap();
            let saved: serde_json::Value = serde_json::from_str(&text).unwrap();
            assert_eq!(saved["language"], written, "{text}");
        }
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_language_that_does_not_read_is_the_one_of_the_system_and_the_rest_is_kept() {
        let (dir, store) = store_for("language-invalid");
        std::fs::create_dir_all(&dir).unwrap();
        let load = |language: &str| {
            let text = format!(
                r#"{{ "sidebar_side": "left", "last_template": "mine.yaml", "key_size": "large",
                    "layout": "fixed", "motion": "reduced", "keep_mouse_off": false{language} }}"#
            );
            std::fs::write(dir.join("prefs.json"), &text).unwrap();
            store.load().map_err(|e| format!("{text}: {e}"))
        };
        // One that reads, so the others are not `None` for another reason.
        assert_eq!(load(r#", "language": "es""#), Ok(in_language(Some("es"))));
        for language in [
            "",
            r#", "language": null"#,
            r#", "language": """#,
            r#", "language": "Spanish""#,
            r#", "language": "es_ES""#,
            r#", "language": 5"#,
            r#", "language": true"#,
            r#", "language": ["es"]"#,
            r#", "language": { "tag": "es" }"#,
        ] {
            assert_eq!(load(language), Ok(in_language(None)), "{language}");
        }
        let _ = std::fs::remove_dir_all(dir);
    }
}
