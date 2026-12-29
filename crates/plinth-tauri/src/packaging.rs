//! Packaging checks: the installer configuration, the app version and the
//! license have to agree across `tauri.conf.json`, Cargo and `ui/package.json`.

use std::collections::BTreeMap;
use std::path::Path;

use plinth_application::GameKeybindProvider;
use plinth_domain::Template;
use plinth_infra::keybinds_static::StaticKeybindProvider;
use plinth_infra::template_dir::TemplateDir;
use plinth_infra::template_fs::FsTemplateSource;
use serde_json::{json, Value};

const LICENSE_ID: &str = "PolyForm-Noncommercial-1.0.0";
const REQUIRED_NOTICE: &str =
    "Required Notice: Copyright thenullstackdeveloper (https://github.com/thenullstackdeveloper)";

fn tauri_conf() -> Value {
    serde_json::from_str(include_str!("../tauri.conf.json")).expect("tauri.conf.json is valid JSON")
}

/// Reads a file relative to the repository root, at run time, so a missing
/// file fails an assertion instead of the build.
fn repo_file(path: &str) -> Option<String> {
    std::fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .join(path),
    )
    .ok()
}

/// Reads a binary file relative to the repository root, at run time.
fn repo_bytes(path: &str) -> Vec<u8> {
    std::fs::read(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .join(path),
    )
    .unwrap_or_else(|error| panic!("{path} can be read: {error}"))
}

fn ui_package() -> Value {
    let text = repo_file("ui/package.json").expect("ui/package.json exists");
    serde_json::from_str(&text).expect("ui/package.json is valid JSON")
}

#[test]
fn the_bundle_builds_a_current_user_nsis_installer() {
    let bundle = &tauri_conf()["bundle"];
    assert_eq!(bundle["active"], json!(true));
    assert_eq!(bundle["targets"], json!(["nsis"]));
    assert_eq!(
        bundle["windows"]["nsis"]["installMode"],
        json!("currentUser")
    );
}

#[test]
fn the_app_version_comes_from_cargo_and_is_0_20_0() {
    assert_eq!(env!("CARGO_PKG_VERSION"), "0.39.0");
    assert_eq!(ui_package()["version"], json!(env!("CARGO_PKG_VERSION")));
    assert_eq!(
        tauri_conf().get("version"),
        None,
        "tauri.conf.json must not set its own version: Tauri takes it from Cargo"
    );
}

#[test]
fn the_license_is_declared_the_same_everywhere() {
    assert_eq!(env!("CARGO_PKG_LICENSE"), LICENSE_ID);
    assert_eq!(tauri_conf()["bundle"]["license"], json!(LICENSE_ID));
    assert_eq!(ui_package()["license"], json!(LICENSE_ID));
}

#[test]
fn the_installer_shows_the_repository_license() {
    assert_eq!(
        tauri_conf()["bundle"]["licenseFile"],
        json!("../../LICENSE")
    );
    let license = repo_file("LICENSE").expect("LICENSE exists at the repository root");
    assert_eq!(license.lines().next(), Some(REQUIRED_NOTICE));
    assert!(license.contains("# PolyForm Noncommercial License 1.0.0"));
    assert!(license.contains("<https://polyformproject.org/licenses/noncommercial/1.0.0>"));
}

#[test]
fn the_build_compiles_the_ui_first() {
    assert_eq!(
        tauri_conf()["build"]["beforeBuildCommand"],
        json!("pnpm --dir ../ui build")
    );
}

#[test]
fn the_installer_ships_the_licence_and_the_notices() {
    assert_eq!(
        tauri_conf()["bundle"]["resources"],
        json!({
            "../../LICENSE": "LICENSE",
            "../../THIRD-PARTY-NOTICES.md": "THIRD-PARTY-NOTICES.md",
            "bundled-templates/": "templates/"
        }),
        "a map, not a list, so every entry lands next to the executable"
    );
    assert!(repo_file("LICENSE").is_some(), "LICENSE exists");
    assert!(
        repo_file("THIRD-PARTY-NOTICES.md").is_some(),
        "THIRD-PARTY-NOTICES.md exists"
    );
}

#[test]
fn the_installer_ships_the_builtin_templates() {
    assert_eq!(
        tauri_conf()["bundle"]["resources"]["bundled-templates/"],
        json!("templates/"),
        "the built-in templates go to `templates` next to the executable"
    );
    assert!(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("bundled-templates")
            .is_dir(),
        "crates/plinth-tauri/bundled-templates exists"
    );
    let mut shipped: Vec<String> =
        std::fs::read_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("bundled-templates"))
            .expect("bundled-templates can be read")
            .map(|entry| {
                let entry = entry.expect("its entries can be read");
                let name = entry.file_name().to_string_lossy().into_owned();
                if entry.path().is_dir() {
                    format!("{name}/")
                } else {
                    name
                }
            })
            .filter(|name| !name.starts_with('.'))
            .collect();
    shipped.sort();
    assert_eq!(
        shipped,
        ["desktop/", "features.yaml", "v-rising/"],
        "everything in bundled-templates is installed"
    );
}

/// The sidebar buttons of `template`, each as its id, its label, the icon it
/// names and whether it shows only that.
fn sidebar_of(template: &Template) -> Vec<(&str, &str, Option<String>, bool)> {
    template
        .sidebar()
        .components
        .iter()
        .map(|button| {
            (
                button.id.as_str(),
                button.visual.label.as_deref().unwrap_or_default(),
                button
                    .visual
                    .icon
                    .map(|icon| template.images()[icon.0].origin.to_string()),
                button.visual.hide_label,
            )
        })
        .collect()
}

/// `back`, `lock`, `mouse` and `home` show only their icon in every template
/// that is installed, and keep the label a screen reader says; `quit` shows
/// its text. The fallback exists to need no icon, so it shows all in text.
#[test]
fn the_built_in_sidebars_are_icons_but_quit() {
    let source = FsTemplateSource::new(StaticKeybindProvider::demo().catalog()).unwrap();
    let icon = |id, label, icon: &str| (id, label, Some(icon.to_string()), true);
    let text = |id, label| (id, label, None, false);
    let back = icon("back", "Back", "lucide:arrow-left");
    let lock = icon("lock", "Lock", "lucide:lock");
    let mouse = icon("mouse", "Mouse", "lucide:mouse-pointer-ban");
    let quit = text("quit", "Quit");
    let expected = [
        (
            "desktop/",
            vec![back.clone(), lock.clone(), mouse.clone(), quit.clone()],
        ),
        (
            "features.yaml",
            vec![back, lock.clone(), mouse.clone(), quit.clone()],
        ),
        (
            "v-rising/",
            vec![
                lock,
                mouse,
                icon("back", "Back", "lucide:undo-2"),
                icon("home", "Home", "game:lorc/castle"),
                quit.clone(),
            ],
        ),
    ];
    let shipped = TemplateDir::new(Path::new(env!("CARGO_MANIFEST_DIR")).join("bundled-templates"));
    let mut names = shipped.list().unwrap();
    names.sort();
    assert_eq!(names, expected.each_ref().map(|(name, _)| *name));
    for (name, sidebar) in expected {
        let template = match source.load_package(&shipped.read(name).unwrap()) {
            Ok(template) => template,
            Err(error) => panic!("`{name}` must load: {}", error.0),
        };
        assert_eq!(sidebar_of(&template), sidebar, "`{name}`");
    }

    let fallback = repo_file("crates/plinth-tauri/templates/desktop-fallback.yaml")
        .expect("desktop-fallback.yaml exists");
    let Ok(fallback) = source.load_str(&fallback) else {
        panic!("the fallback must load");
    };
    assert_eq!(
        sidebar_of(&fallback),
        [
            text("back", "Back"),
            text("lock", "Lock"),
            text("mouse", "Mouse"),
            quit
        ]
    );
}

/// An update copies the new files over the old ones and deletes none, so the
/// installer itself has to delete the templates an earlier Plinth brought.
#[test]
fn the_installer_removes_the_templates_it_no_longer_brings() {
    let conf = tauri_conf();
    let hooks = conf["bundle"]["windows"]["nsis"]["installerHooks"]
        .as_str()
        .expect("tauri.conf.json names the installer hooks");
    assert!(hooks.ends_with("hooks.nsh"), "{hooks}");
    let script = repo_file(&format!("crates/plinth-tauri/{hooks}"))
        .unwrap_or_else(|| panic!("crates/plinth-tauri/{hooks} exists"));

    // What the hook that runs before the files are copied does, without comments.
    let hook: Vec<&str> = script
        .lines()
        .map(str::trim)
        .skip_while(|line| !line.eq_ignore_ascii_case("!macro NSIS_HOOK_PREINSTALL"))
        .skip(1)
        .take_while(|line| !line.eq_ignore_ascii_case("!macroend"))
        .filter(|line| !line.is_empty() && !line.starts_with([';', '#']))
        .collect();
    let mut deleted: Vec<&str> = hook
        .iter()
        .filter(|line| line.to_ascii_lowercase().starts_with("delete "))
        .map(|line| line.split('"').nth(1).unwrap_or(line))
        .collect();
    deleted.sort_unstable();
    assert_eq!(
        deleted,
        [
            r"$INSTDIR\templates\wow-default-keys.yaml",
            r"$INSTDIR\templates\wow-demo.yaml"
        ],
        "NSIS_HOOK_PREINSTALL deletes those two files and no other"
    );
    assert!(
        !script.to_ascii_lowercase().contains("rmdir"),
        "no folder is deleted: {script}"
    );
}

#[test]
fn the_installed_program_is_named_plinth() {
    assert_eq!(
        tauri_conf()["mainBinaryName"],
        json!("Plinth"),
        "the installed executable, and the name Task Manager shows, is Plinth.exe"
    );
}

#[test]
fn the_installer_never_has_the_test_mode() {
    let manifest = repo_file("crates/plinth-tauri/Cargo.toml").expect("Cargo.toml exists");
    assert!(
        manifest.contains("\ntest-mode = []\n"),
        "the feature exists"
    );
    assert!(
        !manifest.contains("\ndefault = "),
        "no feature is on unless someone asks for it"
    );
    // What builds the installer asks for no feature.
    let release = repo_file("ui/scripts/release.mjs").expect("release.mjs exists");
    for (name, text) in [
        ("tauri.conf.json", tauri_conf().to_string()),
        ("release.mjs", release),
    ] {
        assert!(
            !text.contains("test-mode") && !text.contains("features"),
            "{name} asks for a feature"
        );
    }
}

/// The window's Content Security Policy: only the app's own scripts, styles
/// and `data:` images, and no network beyond the IPC bridge.
const CSP: &str = "default-src 'self'; img-src 'self' data:; style-src 'self' 'unsafe-inline'; \
script-src 'self'; connect-src 'self' ipc: http://ipc.localhost; object-src 'none'; \
base-uri 'none'; form-action 'none'";

/// The same policy in development, plus the Vite hot-reload socket.
const DEV_CSP: &str =
    "default-src 'self'; img-src 'self' data:; style-src 'self' 'unsafe-inline'; \
script-src 'self'; connect-src 'self' ipc: http://ipc.localhost ws://localhost:5173; \
object-src 'none'; base-uri 'none'; form-action 'none'";

#[test]
fn the_window_has_a_csp_that_blocks_the_network() {
    let security = &tauri_conf()["app"]["security"];
    assert_eq!(security["csp"], json!(CSP));
    assert_eq!(security["devCsp"], json!(DEV_CSP));
    assert_eq!(
        security["dangerousDisableAssetCspModification"],
        json!(["style-src"]),
        "Tauri must not add hashes to `style-src`: they would void the \
         'unsafe-inline' that Motion's runtime <style> needs"
    );
}

#[test]
fn only_the_panel_window_gets_the_core_permissions() {
    let text = repo_file("crates/plinth-tauri/capabilities/default.json")
        .expect("capabilities/default.json exists");
    let capability: Value = serde_json::from_str(&text).expect("it is valid JSON");
    assert_eq!(
        capability["windows"],
        json!(["main"]),
        "only the panel window gets the core permissions"
    );
    assert_eq!(capability["permissions"], json!(["core:default"]));
}

#[test]
fn the_settings_window_may_only_listen_to_events() {
    let text = repo_file("crates/plinth-tauri/capabilities/settings.json")
        .expect("capabilities/settings.json exists");
    let capability: Value = serde_json::from_str(&text).expect("it is valid JSON");
    assert_eq!(capability["identifier"], json!("settings"));
    assert_eq!(
        capability["windows"],
        json!(["settings"]),
        "the settings window listens to the panel's changes, and nothing else"
    );
    assert_eq!(
        capability["permissions"],
        json!(["core:event:allow-listen", "core:event:allow-unlisten"])
    );
}

/// Every window hears that the language changed, and gets no more for it.
#[test]
fn every_window_may_listen_to_events() {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("capabilities");
    let mut permissions: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for entry in std::fs::read_dir(folder).expect("capabilities can be read") {
        let path = entry.expect("its entries can be read").path();
        let text = std::fs::read_to_string(&path).expect("a capability can be read");
        let capability: Value = serde_json::from_str(&text).expect("it is valid JSON");
        for window in capability["windows"].as_array().expect("its windows") {
            let window = window.as_str().expect("the label of a window");
            let given = capability["permissions"].as_array().expect("a list");
            let given = given.iter().map(|one| one.as_str().unwrap_or("?").into());
            permissions.entry(window.into()).or_default().extend(given);
        }
    }
    let listen = ["core:event:allow-listen", "core:event:allow-unlisten"].map(String::from);
    for given in permissions.values_mut() {
        given.sort();
    }
    assert_eq!(
        permissions,
        BTreeMap::from([
            // It has them all, those of the events with them.
            ("main".to_string(), vec!["core:default".to_string()]),
            ("settings".to_string(), listen.to_vec()),
            ("import".to_string(), listen.to_vec()),
        ])
    );
}

/// The PNG files of the app icon and the side each one must have.
const ICON_PNGS: [(&str, u32); 4] = [
    ("crates/plinth-tauri/icons/32x32.png", 32),
    ("crates/plinth-tauri/icons/128x128.png", 128),
    ("crates/plinth-tauri/icons/128x128@2x.png", 256),
    ("crates/plinth-tauri/icons/icon.png", 512),
];

/// The frame widths an `.ico` header declares: a 6-byte header (`reserved`,
/// `type`, `count`, little-endian) and then one 16-byte entry per frame,
/// whose first byte is the width, 0 meaning 256.
fn ico_frame_widths(bytes: &[u8]) -> Vec<u32> {
    assert!(bytes.len() >= 6, "icon.ico has a header");
    assert_eq!(u16::from_le_bytes([bytes[0], bytes[1]]), 0, "reserved is 0");
    assert_eq!(u16::from_le_bytes([bytes[2], bytes[3]]), 1, "type is icon");
    let count = usize::from(u16::from_le_bytes([bytes[4], bytes[5]]));
    (0..count)
        .map(|index| match bytes[6 + index * 16] {
            0 => 256,
            width => u32::from(width),
        })
        .collect()
}

#[test]
fn the_app_icon_has_every_size() {
    for (path, side) in ICON_PNGS {
        let facts = plinth_infra::image_check::describe(&repo_bytes(path))
            .unwrap_or_else(|error| panic!("{path} is a PNG: {error:?}"));
        assert_eq!((facts.width, facts.height), (side, side), "{path}");
    }
    assert_eq!(
        ico_frame_widths(&repo_bytes("crates/plinth-tauri/icons/icon.ico")),
        [16, 24, 32, 48, 64, 256]
    );
}

#[test]
fn the_app_icon_is_plinths_own() {
    let svg =
        repo_file("assets/icons/plinth/plinth.svg").expect("assets/icons/plinth/plinth.svg exists");
    assert!(svg.contains("#11121a"), "the SVG has the panel background");
    assert!(svg.contains("#e0b05c"), "the SVG has the golden lock key");

    // The byte lengths of the plain squares the Tauri template ships.
    let placeholders = [
        ("32x32.png", 106),
        ("128x128.png", 299),
        ("128x128@2x.png", 666),
        ("icon.png", 1_817),
        ("icon.ico", 1_960),
        ("icon.icns", 12_672),
    ];
    for (name, placeholder_len) in placeholders {
        let path = format!("crates/plinth-tauri/icons/{name}");
        assert_ne!(
            repo_bytes(&path).len(),
            placeholder_len,
            "{path} is still the Tauri placeholder"
        );
    }
    for (path, _) in ICON_PNGS {
        let len = repo_bytes(path).len();
        assert!(len > 800, "{path} weighs {len} bytes, a plain square");
    }
}
