//! Packaging checks: the installer configuration, the app version and the
//! license have to agree across `tauri.conf.json`, Cargo and `ui/package.json`.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use plinth_application::testing::{FakeClock, FakeInputSender, InMemoryConfigStore};
use plinth_application::GameKeybindProvider;
use plinth_domain::{LanguageTag, PanelSize, Template};
use plinth_infra::data_dir::DataDir;
use plinth_infra::keybinds_static::StaticKeybindProvider;
use plinth_infra::strict_yaml;
use plinth_infra::template_dir::{TemplateDir, TemplatePackage};
use plinth_infra::template_fs::FsTemplateSource;
use serde_json::{json, Value};

use crate::panel::Panel;
use crate::say::UiLanguage;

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
    assert_eq!(env!("CARGO_PKG_VERSION"), "0.41.0");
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
    let mut resources = tauri_conf()["bundle"]["resources"].clone();
    // Those of the widgets are in `the_installer_ships_the_widgets_and_not_what_makes_them`.
    resources
        .as_object_mut()
        .expect("a map")
        .retain(|_, to| !to.as_str().unwrap_or_default().starts_with("plugins/"));
    assert_eq!(
        resources,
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
        ["contraband/", "desktop/", "features.yaml", "v-rising/"],
        "everything in bundled-templates is installed"
    );
}

/// The files under `folder`, at any depth, by their path from there.
fn files_under(folder: &Path) -> Vec<String> {
    let entries = std::fs::read_dir(folder)
        .unwrap_or_else(|error| panic!("{} can be read: {error}", folder.display()));
    let mut files = Vec::new();
    for entry in entries {
        let path = entry.expect("its entries can be read").path();
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        if path.is_dir() {
            let inside = files_under(&path).into_iter();
            files.extend(inside.map(|file| format!("{name}/{file}")));
        } else {
            files.push(name);
        }
    }
    files
}

/// Where each file of `plugins/` is installed, as Tauri reads `resources`: a file to its place, and
/// a folder, or the files of one with `*`, into another.
fn installed_plugins() -> Vec<String> {
    let conf = tauri_conf();
    let resources = conf["bundle"]["resources"].as_object().expect("a map");
    let mut installed = Vec::new();
    for (from, to) in resources {
        let to = to.as_str().expect("where it goes");
        if !to.starts_with("plugins/") {
            continue;
        }
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(from);
        if let Some((folder, ending)) = from.split_once('*') {
            let files = files_under(&Path::new(env!("CARGO_MANIFEST_DIR")).join(folder));
            let files = files.into_iter().filter(|file| file.ends_with(ending));
            installed.extend(files.map(|file| format!("{to}{file}")));
        } else if path.is_dir() {
            installed.extend(files_under(&path).iter().map(|file| format!("{to}{file}")));
        } else {
            assert!(path.is_file(), "{from} is not there");
            installed.push(to.to_string());
        }
    }
    installed.sort();
    installed
}

/// The card, the brain and every look of each, and neither the source of the brain nor what
/// compiles it.
#[test]
fn the_installer_ships_the_widgets_and_not_what_makes_them() {
    let plugin = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../plugins/performance-meter");
    assert!(
        plugin.is_dir(),
        "plugins/performance-meter is not there yet"
    );
    let mut looks = files_under(&plugin.join("looks"));
    looks.sort();
    assert_eq!(looks, ["bar.svg", "gauge.svg", "radar.svg"]);
    let mut expected: Vec<String> = looks.iter().map(|file| format!("looks/{file}")).collect();
    expected.extend(["brain.wasm".into(), "plugin.json".into()]);
    expected.sort();
    let expected: Vec<String> = expected
        .iter()
        .map(|file| format!("plugins/performance-meter/{file}"))
        .collect();
    assert_eq!(installed_plugins(), expected);
}

/// Every text of the card of each widget Plinth brings, as those of its templates.
#[test]
fn every_text_of_a_widget_is_in_every_language() {
    let card = repo_file("plugins/performance-meter/plugin.json")
        .expect("plugins/performance-meter/plugin.json is not there yet");
    let card: Value = serde_json::from_str(&card).expect("it is JSON");
    let (mut texts, mut faults) = (0, Vec::new());
    each_key(&card, "", &mut |at, key, value| {
        if !["label", "name", "description"].contains(&key) {
            return;
        }
        texts += 1;
        let english = value["en"].as_str().unwrap_or_default();
        let same = |tag: &str| value[tag] == value["en"];
        // The name of the widget and what is measured are called the same everywhere, and a radar,
        // in the languages of Latin letters. They are written in the ten all the same.
        let alike = match english {
            "Performance Meter" | "CPU" | "RAM" => {
                UiLanguage::ALL.iter().all(|one| same(one.tag()))
            }
            // As the panel writes it beside the number.
            "GB" => UiLanguage::ALL.iter().all(|one| match one {
                UiLanguage::French => value["fr"] == "Go",
                UiLanguage::Russian => value["ru"] == "ГБ",
                one => same(one.tag()),
            }),
            "Radar" => {
                UiLanguage::ALL
                    .iter()
                    .all(|one| value[one.tag()].is_string())
                    && !OTHER_LETTERS.iter().any(|tag| same(tag))
            }
            _ => false,
        };
        if alike {
            return;
        }
        if let Some(fault) = lacks(value) {
            faults.push(format!("{}: {fault}", join(at, key)));
        }
    });
    // The name, the description, two params with two options each, four settings, a look and its parts.
    assert!(texts >= 20, "only {texts} texts");
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}

/// The rule `number` of the roadmap, on one line.
fn rule_of_the_roadmap(number: usize) -> String {
    let roadmap = repo_file("docs/roadmap.md").expect("docs/roadmap.md exists");
    let rules = roadmap
        .split_once("## Non-negotiable rules")
        .expect("it has the rules")
        .1;
    let rules = rules.split("\n---").next().unwrap();
    let start = rules.find(&format!("\n{number}. ")).expect("the rule");
    let rule = &rules[start..];
    let end = rule.find(&format!("\n{}. ", number + 1));
    let rule = &rule[..end.unwrap_or(rule.len())];
    rule.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// What a widget shows is a reading, so it fires nothing; and a template asks for one by its name.
#[test]
fn the_rules_of_the_roadmap_count_the_widgets() {
    let readings = rule_of_the_roadmap(2);
    assert!(readings.contains("it never fires one"), "{readings}");
    assert!(readings.contains("widget"), "{readings}");

    let templates = rule_of_the_roadmap(4);
    for text in [
        "widgets by name, with settings of a closed set of types",
        "a template never carries a path or a command",
    ] {
        assert!(templates.contains(text), "{text}: {templates}");
    }
    // Nobody can install one yet.
    for text in ["install", "permission"] {
        assert!(!templates.contains(text), "{text}: {templates}");
    }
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

/// Every button of the sidebars says what it is, though it is not read: `back`,
/// `lock`, `mouse` and `home` show only their icon in the templates that are
/// installed, and `quit` its text, but for `contraband/` and `desktop/`, whose four have a
/// picture and no icon. The fallback exists to need neither, so it shows all in text.
#[test]
fn the_built_in_sidebars_say_what_each_button_is() {
    let source = FsTemplateSource::new(StaticKeybindProvider::demo().catalog()).unwrap();
    let icon = |id, label, icon: &str| (id, label, Some(icon.to_string()), true);
    let text = |id, label| (id, label, None, false);
    let picture = |id, label| (id, label, None, true);
    let back = icon("back", "Back", "lucide:arrow-left");
    let lock = icon("lock", "Lock", "lucide:lock");
    let mouse = icon("mouse", "Mouse", "lucide:mouse-pointer-ban");
    let quit = text("quit", "Quit");
    let controls = vec![
        picture("back", "Back"),
        picture("lock", "Lock"),
        picture("mouse", "Mouse"),
        picture("quit", "Quit"),
    ];
    let expected = [
        ("contraband/", controls.clone()),
        ("desktop/", controls),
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
            Err(error) => panic!("`{name}` must load: {}", error),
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

/// The hooks of the installer, whole.
fn installer_hooks() -> String {
    let conf = tauri_conf();
    let hooks = conf["bundle"]["windows"]["nsis"]["installerHooks"]
        .as_str()
        .expect("tauri.conf.json names the installer hooks");
    assert!(hooks.ends_with("hooks.nsh"), "{hooks}");
    repo_file(&format!("crates/plinth-tauri/{hooks}"))
        .unwrap_or_else(|| panic!("crates/plinth-tauri/{hooks} exists"))
}

/// What the hook `name` of `script` does, line by line, without comments.
/// Nothing if it is not there.
fn hook<'a>(script: &'a str, name: &str) -> Vec<&'a str> {
    script
        .lines()
        .map(str::trim)
        .skip_while(|line| !line.eq_ignore_ascii_case(&format!("!macro {name}")))
        .skip(1)
        .take_while(|line| !line.eq_ignore_ascii_case("!macroend"))
        .filter(|line| !line.is_empty() && !line.starts_with([';', '#']))
        .collect()
}

/// An update copies the new files over the old ones and deletes none, so the
/// installer itself has to delete the templates an earlier Plinth brought.
#[test]
fn the_installer_removes_the_templates_it_no_longer_brings() {
    let script = installer_hooks();
    // It runs before the files are copied.
    let mut deleted: Vec<&str> = hook(&script, "NSIS_HOOK_PREINSTALL")
        .into_iter()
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
    // The installer deletes no folder. The uninstaller does, when it is asked to.
    for name in ["NSIS_HOOK_PREINSTALL", "NSIS_HOOK_POSTINSTALL"] {
        for line in hook(&script, name) {
            let line = line.to_ascii_lowercase();
            assert!(
                !line.starts_with("rmdir") && !line.starts_with("call "),
                "{name}: {line}"
            );
        }
    }
}

/// Tauri deletes the folders with the identifier of the app when its box is
/// ticked, and Plinth keeps the user's things in another one.
#[test]
fn the_uninstaller_deletes_the_user_s_data_only_when_its_box_is_ticked() {
    let data = DataDir::user().expect("the user has a folder");
    let folder = data.path().file_name().and_then(|name| name.to_str());
    let folder = folder.expect("the folder has a name");

    assert_eq!(
        hook(&installer_hooks(), "NSIS_HOOK_POSTUNINSTALL"),
        [
            "${If} $AskedToDelete = 1",
            "SetShellVarContext current",
            r#"${If} $APPDATA != """#,
            "${If} $DeleteAppDataCheckboxState = 1",
            "${AndIf} $UpdateMode <> 1",
            &format!(r#"Push "$APPDATA\{folder}""#),
            "Call un.DeleteTree",
            "${EndIf}",
            // Whatever the reason, what is still there is told.
            &format!(r#"${{If}} ${{FileExists}} "$APPDATA\{folder}""#),
            &format!(r#"!insertmacro SAY_DATA_IS_KEPT "$APPDATA\{folder}""#),
            "${EndIf}",
            "${EndIf}",
            "${EndIf}",
        ]
    );
}

/// A newer installer can run the uninstaller of the version it replaces, with
/// its windows and without `/UPDATE`. It runs it where it is, and Windows runs
/// a copy with another name.
#[test]
fn an_update_never_deletes_the_user_s_data() {
    assert_eq!(
        hook(&installer_hooks(), "NSIS_HOOK_PREUNINSTALL"),
        [
            "StrCpy $AskedToDelete $DeleteAppDataCheckboxState",
            r#"${If} $EXEFILE == "uninstall.exe""#,
            "StrCpy $DeleteAppDataCheckboxState 0",
            "${EndIf}",
        ]
    );
}

/// `RMDir /r` goes into a link to a folder and deletes what is there.
#[test]
fn the_uninstaller_never_deletes_through_a_link() {
    let script = installer_hooks().to_ascii_lowercase();
    let recursive = script
        .lines()
        .map(str::trim)
        .find(|line| line.starts_with("rmdir ") && line.contains(" /r "));
    assert_eq!(recursive, None);
}

/// What NSIS calls each language of Plinth.
fn nsis_name(language: UiLanguage) -> &'static str {
    match language {
        UiLanguage::English => "English",
        UiLanguage::Spanish => "Spanish",
        UiLanguage::BrazilianPortuguese => "PortugueseBR",
        UiLanguage::French => "French",
        UiLanguage::German => "German",
        UiLanguage::Polish => "Polish",
        UiLanguage::Russian => "Russian",
        UiLanguage::SimplifiedChinese => "SimpChinese",
        UiLanguage::Japanese => "Japanese",
        UiLanguage::Korean => "Korean",
    }
}

/// The user ticked the box and their data is still there: it is told in the
/// language of the uninstaller, with the letters of each one.
#[test]
fn the_data_that_is_kept_is_told_in_every_language() {
    let script = installer_hooks();
    assert!(script.starts_with('\u{feff}'), "NSIS reads it as UTF-8");
    let said = hook(&script, "SAY_DATA_IS_KEPT folder");
    let texts_after = |line: &str| -> Vec<&str> {
        let at = said.iter().position(|one| *one == line);
        let at = at.unwrap_or_else(|| panic!("no `{line}`"));
        said[at + 1..at + 3].to_vec()
    };
    let mut texts = vec![texts_after("Push $1")];
    for language in UiLanguage::ALL.into_iter().skip(1) {
        let name = nsis_name(language).to_ascii_uppercase();
        texts.push(texts_after(&format!(
            "${{If}} $LANGUAGE = ${{LANG_{name}}}"
        )));
    }
    for (index, text) in texts.iter().enumerate() {
        assert!(text[0].starts_with("StrCpy $0 \""), "{text:?}");
        assert!(text[1].starts_with("StrCpy $1 \""), "{text:?}");
        assert!(!texts[..index].contains(text), "twice: {text:?}");
    }
}

#[test]
fn the_installer_speaks_the_languages_of_plinth_without_asking() {
    let nsis = &tauri_conf()["bundle"]["windows"]["nsis"];
    // English is the first: the one it speaks when it has not that of Windows.
    assert_eq!(nsis["languages"], json!(UiLanguage::ALL.map(nsis_name)));
    assert_eq!(nsis["languages"][0], json!("English"));
    assert_eq!(nsis["displayLanguageSelector"], json!(false));
    // Tauri brings the texts of the others.
    assert_eq!(
        nsis["customLanguageFiles"],
        json!({ "Polish": "windows/Polish.nsh" })
    );
}

/// The key, the language and the text of each `LangString` of `script`. A
/// line that is neither one nor a comment is told.
fn lang_strings(script: &str) -> Vec<(&str, &str, &str)> {
    script
        .trim_start_matches('\u{feff}')
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with([';', '#']))
        .map(|line| {
            let mut words = line.splitn(4, ' ');
            let (Some("LangString"), Some(key), Some(language), Some(text)) =
                (words.next(), words.next(), words.next(), words.next())
            else {
                panic!("not a `LangString <key> <language> \"<text>\"`: {line}");
            };
            let text = text
                .trim()
                .strip_prefix('"')
                .and_then(|text| text.strip_suffix('"'))
                .unwrap_or_else(|| panic!("a text without its quotes: {line}"));
            (key, language, text)
        })
        .collect()
}

#[test]
fn the_installer_has_every_text_in_polish() {
    let recorded = include_str!("../tests/fixtures/nsis-keys.txt");
    let (first, keys) = recorded.split_once('\n').expect("a line, and the keys");
    // Another version may have other texts: write the file again from its
    // English.nsh, and Polish.nsh with it.
    let cli = ui_package()["devDependencies"]["@tauri-apps/cli"].clone();
    assert_eq!(
        first.trim_end(),
        format!(
            "# The texts of the installer of @tauri-apps/cli {}, from its English.nsh.",
            cli.as_str().expect("ui/package.json has @tauri-apps/cli")
        )
    );
    let mut keys: Vec<&str> = keys.lines().map(str::trim).collect();
    keys.sort_unstable();
    assert!(keys.contains(&"uninstallApp"), "{keys:?}");

    let polish = repo_file("crates/plinth-tauri/windows/Polish.nsh")
        .expect("crates/plinth-tauri/windows/Polish.nsh exists");
    let texts = lang_strings(&polish);
    let mut written: Vec<&str> = texts.iter().map(|&(key, _, _)| key).collect();
    written.sort_unstable();
    assert_eq!(written, keys, "each text once, and no other");
    for &(key, language, text) in &texts {
        assert_eq!(language, "${LANG_POLISH}", "{key}");
        assert!(!text.trim().is_empty(), "{key} is empty");
        assert!(
            !text.replace("$\\\"", "").contains('"'),
            "{key} has a quote that ends it: {text}"
        );
    }

    // What the installer puts in a text is still in it.
    let text_of = |wanted: &str| {
        let found = texts.iter().find(|&&(key, _, _)| key == wanted);
        found.map_or("", |&(_, _, text)| text)
    };
    for (key, value) in [
        ("appRunning", "{{product_name}}"),
        ("appRunningOkKill", "{{product_name}}"),
        ("failedToKillApp", "{{product_name}}"),
        ("noPermissionToCloseApp", "{{product_name}}"),
        ("alreadyInstalledLong", "${VERSION}"),
        ("olderOrUnknownVersionInstalled", "$R4"),
        ("webview2DownloadError", "$0"),
        ("webview2InstallError", "$1"),
    ] {
        assert!(text_of(key).contains(value), "{key} has lost its {value}");
    }
}

#[test]
fn the_installer_keeps_its_language_for_the_uninstaller() {
    // Without it, the uninstaller asks for a language after an installation
    // that had no windows.
    let script = installer_hooks();
    let kept: Vec<String> = hook(&script, "NSIS_HOOK_POSTINSTALL")
        .into_iter()
        .map(|line| line.replace("\"$LANGUAGE\"", "$LANGUAGE"))
        .collect();
    assert_eq!(
        kept,
        [r#"WriteRegStr HKCU "${MANUPRODUCTKEY}" "Installer Language" $LANGUAGE"#]
    );
    // That key is made of these two: `check-installer.ps1` looks for it there.
    let conf = tauri_conf();
    assert_eq!(conf["bundle"]["publisher"], json!("thenullstackdeveloper"));
    assert_eq!(conf["productName"], json!("Plinth"));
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

// --- The templates of the repository, in every language of Plinth ---

/// The texts a template of Plinth may write once, for every language: the
/// names of programs, of keys and of what the system measures, and a value
/// alone.
const SAME_EVERYWHERE: &[&str] = &[
    // Programs.
    "1Password",
    "Battle.net",
    "Claude",
    "Discord",
    "Gemini",
    "Razer",
    "Slack",
    "Spotify",
    "Steam",
    "Telegram",
    "WhatsApp",
    // Keys.
    "Ctrl+A",
    "Ctrl+C",
    "Ctrl+F",
    "Ctrl+S",
    "Ctrl+V",
    "Ctrl+Y",
    "Ctrl+Z",
    "F5",
    "Num 8",
    // What is measured, and its value.
    "CPU",
    "CPU {value}%",
    "RAM",
    "RAM {value}%",
    "{value}",
    "{value} GB",
    "{value}%",
];

/// The texts whose translations read as the English in more languages than
/// [`untranslated`] allows, each with why.
const ALIKE: &[(&str, &str)] = &[
    ("Combo", "the languages of Latin letters took the word"),
    (
        "Terminal",
        "it is the same word in the languages of Latin letters",
    ),
    (
        "V Blood",
        "a name of the game, kept in the languages of Latin letters",
    ),
    ("Zoom", "the languages of Latin letters took the word"),
];

/// The languages of Plinth that do not write with Latin letters: a word of
/// theirs is never the English one.
const OTHER_LETTERS: [&str; 4] = ["ru", "zh-Hans", "ja", "ko"];

fn crate_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

/// Every template under `folder`, at any depth, by its path from there. Links
/// are not followed, nor are hidden folders and what a build or an
/// installation leaves entered.
fn templates_under(folder: &Path) -> BTreeMap<String, String> {
    fn walk(root: &Path, folder: &Path, found: &mut BTreeMap<String, String>) {
        let entries = std::fs::read_dir(folder)
            .unwrap_or_else(|error| panic!("{} can be read: {error}", folder.display()));
        for entry in entries {
            let entry = entry.expect("its entries can be read");
            let (path, kind) = (entry.path(), entry.file_type().expect("its kind"));
            let name = entry.file_name().to_string_lossy().into_owned();
            if kind.is_dir() {
                let skipped = ["node_modules", "target", "dist"].contains(&name.as_str());
                if !skipped && !name.starts_with('.') {
                    walk(root, &path, found);
                }
            } else if kind.is_file() && (name.ends_with(".yaml") || name.ends_with(".yml")) {
                let text = std::fs::read_to_string(&path)
                    .unwrap_or_else(|error| panic!("{} can be read: {error}", path.display()));
                if text.lines().any(|line| line.starts_with("schema_version:")) {
                    let from_root = path.strip_prefix(root).expect("it is under the root");
                    let from_root = from_root.to_string_lossy().replace('\\', "/");
                    found.insert(from_root, text);
                }
            }
        }
    }
    let mut found = BTreeMap::new();
    walk(folder, folder, &mut found);
    assert!(!found.is_empty(), "no template under {}", folder.display());
    found
}

/// The place `next` in the place `at`: `pages.home`.
fn join(at: &str, next: &str) -> String {
    if at.is_empty() {
        next.to_string()
    } else {
        format!("{at}.{next}")
    }
}

/// Calls `see` with each key of each mapping of `value`, with its value and
/// where its mapping is: `pages.home.components.clock`, by the `id` of what
/// has one.
fn each_key<'a>(value: &'a Value, at: &str, see: &mut dyn FnMut(&str, &'a str, &'a Value)) {
    match value {
        Value::Object(entries) => {
            for (key, value) in entries {
                see(at, key, value);
                each_key(value, &join(at, key), see);
            }
        }
        Value::Array(items) => {
            for (index, item) in items.iter().enumerate() {
                let index = index.to_string();
                let id = item.get("id").and_then(Value::as_str).unwrap_or(&index);
                each_key(item, &join(at, id), see);
            }
        }
        _ => {}
    }
}

/// What `text`, a label, a sublabel or a name, lacks of being said in every
/// language of Plinth.
fn lacks(text: &Value) -> Option<String> {
    let entries = match text {
        Value::String(text) if SAME_EVERYWHERE.contains(&text.as_str()) => return None,
        Value::Object(entries) => entries,
        other => return Some(format!("{other} is written once")),
    };
    let missing: Vec<&str> = UiLanguage::ALL
        .into_iter()
        .map(UiLanguage::tag)
        .filter(|tag| !entries.contains_key(*tag))
        .collect();
    if !missing.is_empty() {
        return Some(format!("{text} is not in {}", missing.join(", ")));
    }
    untranslated(entries).or_else(|| {
        // A reading keeps its place in every language.
        let english = entries["en"].as_str()?;
        let values = |text: &str| text.matches("{value}").count();
        let lost: Vec<&str> = entries
            .iter()
            .filter(|(_, said)| said.as_str().map(values) != Some(values(english)))
            .map(|(tag, _)| tag.as_str())
            .collect();
        (!lost.is_empty()).then(|| format!("{text} loses its value in {}", lost.join(", ")))
    })
}

/// Why `entries`, a text in the ten languages, looks forgotten: it is the
/// English in more than half of the other nine, or in one that has other
/// letters.
fn untranslated(entries: &serde_json::Map<String, Value>) -> Option<String> {
    let english = entries["en"].as_str().unwrap_or_default();
    if SAME_EVERYWHERE.contains(&english) || ALIKE.iter().any(|(text, _)| *text == english) {
        return None;
    }
    let same: Vec<&str> = UiLanguage::ALL
        .into_iter()
        .map(UiLanguage::tag)
        .filter(|tag| *tag != "en" && entries[*tag] == entries["en"])
        .collect();
    let forgotten = same.len() * 2 > 9 || same.iter().any(|tag| OTHER_LETTERS.contains(tag));
    forgotten.then(|| format!("\"{english}\" is still in English in {}", same.join(", ")))
}

/// Every text of the templates under each of `folders` that is not in every
/// language, with where it is.
fn not_in_every_language(folders: &[&str]) -> Vec<String> {
    let mut faults = Vec::new();
    for folder in folders {
        for (name, text) in templates_under(&crate_dir().join(folder)) {
            let template = strict_yaml::from_str(&text)
                .unwrap_or_else(|error| panic!("{folder}/{name} is read: {error}"));
            let mut texts = 0;
            each_key(&template, "", &mut |at, key, value| {
                // Which widget a button has is said by its name, which nobody reads.
                let is_a_widget = key == "name" && at.ends_with(".widget");
                if ["label", "sublabel", "name"].contains(&key) && !is_a_widget {
                    texts += 1;
                    // The title of a template can be a name of its own, as that of a
                    // game is, and then it is written once.
                    if (at, key) == ("metadata", "name") && value.is_string() {
                        return;
                    }
                    if let Some(fault) = lacks(value) {
                        faults.push(format!("{folder}/{name} {}: {fault}", join(at, key)));
                    }
                }
            });
            // The smallest template there can be has a key and no text.
            assert!(
                texts > 0 || name == "minimal.yaml",
                "{folder}/{name} has no texts"
            );
        }
    }
    faults
}

/// Every label, second line and name of the templates Plinth brings, those of
/// a state too, is in the ten languages, unless it is the same in all.
#[test]
fn every_built_in_text_is_in_every_language() {
    let faults = not_in_every_language(&["bundled-templates", "templates"]);
    assert!(
        faults.is_empty(),
        "{} texts:\n{}",
        faults.len(),
        faults.join("\n")
    );
}

/// The same for the reference templates, which Storybook shows.
#[test]
fn every_reference_text_is_in_every_language() {
    let faults = not_in_every_language(&["tests/reference"]);
    assert!(
        faults.is_empty(),
        "{} texts:\n{}",
        faults.len(),
        faults.join("\n")
    );
}

#[test]
fn a_text_that_is_not_in_every_language_is_told() {
    let ten = |change: &[(&str, &str)]| {
        let mut text = json!({
            "en": "Close", "es": "Cerrar", "pt-BR": "Fechar", "fr": "Fermer",
            "de": "Schließen", "pl": "Zamknij", "ru": "Закрыть", "zh-Hans": "关闭",
            "ja": "閉じる", "ko": "닫기"
        });
        for (tag, said) in change {
            text[*tag] = json!(said);
        }
        text
    };
    let latin = ["es", "pt-BR", "fr", "de", "pl"];
    let in_english = |tags: &[&'static str]| {
        let change: Vec<_> = tags.iter().map(|tag| (*tag, "Close")).collect();
        lacks(&ten(&change))
    };
    assert_eq!(lacks(&ten(&[])), None);
    assert_eq!(lacks(&json!("F5")), None);
    assert_eq!(
        lacks(&json!("Close")).as_deref(),
        Some("\"Close\" is written once")
    );
    let mut nine = ten(&[]);
    nine.as_object_mut().unwrap().remove("pl");
    let fault = lacks(&nine).expect("Polish is missing");
    assert!(fault.ends_with(" is not in pl"), "{fault}");
    // Four of nine may be the English word; five, or one of other letters, not.
    assert_eq!(in_english(&latin[..4]), None);
    assert_eq!(
        in_english(&latin).as_deref(),
        Some("\"Close\" is still in English in es, pt-BR, fr, de, pl")
    );
    assert_eq!(
        in_english(&["ja"]).as_deref(),
        Some("\"Close\" is still in English in ja")
    );
    let fault = lacks(&ten(&[("en", "Close {value}")])).expect("the value is lost");
    assert!(fault.contains(" loses its value in "), "{fault}");
}

/// A panel of `size` on `package`, with its texts in `language`.
fn panel_in(
    package: &TemplatePackage,
    size: PanelSize,
    language: LanguageTag,
) -> Result<Panel<FakeInputSender, StaticKeybindProvider, FakeClock, InMemoryConfigStore>, String> {
    let mut panel = Panel::new(
        package,
        StaticKeybindProvider::demo(),
        FakeInputSender::new(),
        FakeClock::new(),
        InMemoryConfigStore::default(),
        size,
    )
    .map_err(|error| error.to_string())?;
    panel.set_languages(vec![language], None);
    Ok(panel)
}

/// Every template Plinth brings opens in each of its languages and is seen in
/// it, in the window and on a low touch screen.
#[test]
fn every_built_in_loads_in_every_language() {
    let shipped = TemplateDir::new(crate_dir().join("bundled-templates"));
    let mut packages: Vec<(String, TemplatePackage)> = shipped
        .list()
        .unwrap()
        .into_iter()
        .map(|name| {
            let package = shipped.read(&name).unwrap();
            (name, package)
        })
        .collect();
    assert!(!packages.is_empty(), "no built-in template");
    let embedded = TemplateDir::new(crate_dir().join("templates"));
    for name in embedded.list().unwrap() {
        packages.push((name.clone(), embedded.read(&name).unwrap()));
    }
    let mut faults = Vec::new();
    for (name, package) in &packages {
        for (width, height) in [(900, 300), (1920, 480)] {
            for language in UiLanguage::ALL {
                let place = format!("{name} at {width} × {height} in {}", language.tag());
                match panel_in(package, PanelSize { width, height }, language.language()) {
                    Err(error) => faults.push(format!("{place} does not open: {error}")),
                    Ok(panel) => {
                        let seen = panel.render().language;
                        if seen.as_deref() != Some(language.tag()) {
                            faults.push(format!("{place} is seen in {seen:?}"));
                        }
                    }
                }
            }
        }
    }
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}

/// The template kept with its languages the old way, `languages:`, from the
/// root of the repository: those users have still load.
const OLD_FORM: &str = "crates/plinth-tauri/tests/fixtures/templates/old-languages.yaml";

/// What goes with a page counts what is written so too: beside the new way, and alone.
const BOTH_FORMS: &str = "crates/plinth-tauri/tests/fixtures/templates/apart.yaml";
const ALONE: &str = "crates/plinth-tauri/tests/fixtures/templates/apart-old.yaml";

/// No template of the repository says its languages the old way, but the
/// messages about it, the one that shows it still loads and the two whose
/// buttons lead somewhere in some languages alone.
#[test]
fn no_template_keeps_the_old_languages() {
    let mut old = Vec::new();
    for (name, text) in templates_under(&crate_dir().join("../..")) {
        if name.starts_with("crates/plinth-tauri/tests/messages/") {
            continue;
        }
        let template =
            strict_yaml::from_str(&text).unwrap_or_else(|error| panic!("{name} is read: {error}"));
        let mut uses = false;
        each_key(&template, "", &mut |_, key, _| uses |= key == "languages");
        if uses {
            old.push(name);
        }
    }
    old.sort();
    assert_eq!(old, [ALONE, BOTH_FORMS, OLD_FORM]);
}

#[test]
fn a_template_with_the_old_languages_still_loads() {
    let text = repo_file(OLD_FORM).expect("it exists");
    let source = FsTemplateSource::new(StaticKeybindProvider::demo().catalog()).unwrap();
    let template = source
        .load_str(&text)
        .unwrap_or_else(|error| panic!("it must load: {error}"));
    let spanish = LanguageTag::parse("es").unwrap();
    let said = |template: &Template| {
        let button = &template.pages()[0].components()[0];
        let on = &button.show.as_ref().expect("it shows its state").faces[0];
        [
            template.pages()[0].name().map(|name| name.as_str().into()),
            template.folders()[0]
                .name()
                .map(|name| name.as_str().into()),
            button.visual.label.clone(),
            on.label.clone(),
        ]
        .map(Option::unwrap_or_default)
    };
    assert_eq!(said(&template), ["Main", "Tools", "Torch", "Torch on"]);
    assert_eq!(
        said(&template.in_language(Some(&spanish), None)),
        [
            "Principal",
            "Herramientas",
            "Antorcha",
            "Antorcha encendida"
        ]
    );
    // And what it sends in Spanish.
    let find = |template: &Template| template.pages()[0].components()[1].action.clone();
    assert_ne!(
        find(&template),
        find(&template.in_language(None, Some(&spanish)))
    );
}

/// The guides call the template Plinth opens with by its title, which is the same in every
/// language; `Desktop` is only the plain one compiled into it, which they do not tell of.
#[test]
fn the_guides_call_the_first_template_night_shift() {
    for guide in [
        "docs/templates.md",
        "docs/your-templates.md",
        "docs/using-plinth.md",
        "docs/status.md",
        "docs/assistant/plinth-templates/SKILL.md",
    ] {
        let text = repo_file(guide).unwrap_or_else(|| panic!("{guide} is read"));
        assert!(text.contains("Night Shift"), "{guide} does not name it");
        for old in [
            "**Desktop**",
            "### Desktop",
            "`Desktop 2`",
            "\"Desktop\" (`builtin:desktop/`)",
            "the template is «Escritorio»",
        ] {
            assert!(!text.contains(old), "{guide} still says {old}");
        }
    }
}

/// Who translates is not told to write less for the window: it grows with what it says.
#[test]
fn who_translates_is_told_that_the_window_grows() {
    let text = repo_file("docs/translating.md").expect("the guide is read");
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    for old in ["is written shorter", "does not grow"] {
        assert!(!text.contains(old), "it still says «{old}»");
    }
    assert!(
        text.contains("the settings window grows"),
        "it does not say it"
    );
}
