//! `Launchers` from `launchers.json`, next to `prefs.json` in
//! the [`DataDir`]: what each name a template's
//! `app.launch:<name>` points to opens. Plinth reads the file at startup and
//! with "Reload templates". It writes it only when the user imports a Stream
//! Deck profile whose keys open links or programs: [`merge_launchers`] adds
//! them after what is there, shown only if the user ticked them, and
//! [`launchers_json`] writes the list back.
//!
//! ```json
//! { "launchers": [ { "name": "discord", "target": "discord://", "args": [], "show": true } ] }
//! ```
//!
//! `args` and `show` are optional (`[]` and `true`); any other field, a
//! name that is not a launcher name or is there twice, and an empty
//! `target` make the whole file an error. The order of the list is kept.
//! Without the file, Plinth uses its own list, [`default_launchers`].

use std::path::{Path, PathBuf};

use plinth_application::{LaunchError, Launchers};
use plinth_domain::LauncherName;
use serde::{Deserialize, Serialize};

use crate::data_dir::DataDir;
use crate::streamdeck::ProposedLauncher;

/// The file's name, in the folder of `prefs.json`.
pub const LAUNCHERS_FILE: &str = "launchers.json";

/// Why the launchers of [`LAUNCHERS_FILE`] cannot be used.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum LaunchersFileError {
    /// It is there and cannot be read: what the system says.
    #[error("launchers.json cannot be read: {0}")]
    Unreadable(String),
    /// It is not written as it has to be: what its reader says.
    #[error("launchers.json is not valid: {0}")]
    NotValid(String),
    /// `name` is not a launcher name.
    #[error("launchers.json: `{name}` is not a launcher name: 1 to 32 lower-case letters, digits, `_` or `-`, starting with a letter or a digit")]
    BadName { name: String },
    /// Two launchers are called `name`.
    #[error("launchers.json: the launcher `{name}` is there twice")]
    Twice { name: LauncherName },
    /// The launcher `name` opens nothing.
    #[error("launchers.json: the launcher `{name}` has an empty target")]
    EmptyTarget { name: LauncherName },
}

/// Where the `launchers.json` of `data` is.
pub fn launchers_path(data: &DataDir) -> PathBuf {
    data.path().join(LAUNCHERS_FILE)
}

/// What a launcher opens: a link, by the application its scheme belongs to,
/// or a program.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LaunchTarget {
    /// A target that starts with a scheme (`discord://`, `spotify:`,
    /// `https://…`).
    Link(String),
    /// Any other target: a path to a program or a shortcut (`C:\…\app.exe`)
    /// or a bare program name (`calc.exe`), which Windows looks for.
    Program(String),
}

impl LaunchTarget {
    /// `target` as a link if it starts with a scheme: a letter, then one or
    /// more letters, digits, `+`, `.` or `-`, then `:`. A single letter
    /// before `:` is a drive (`C:\`), not a scheme. Anything else is a
    /// program. `None` for an empty target.
    pub fn parse(target: &str) -> Option<Self> {
        if target.is_empty() {
            return None;
        }
        let scheme = target.split_once(':').map(|(scheme, _)| scheme);
        let is_scheme = scheme.is_some_and(|scheme| {
            let mut chars = scheme.chars();
            chars.next().is_some_and(|c| c.is_ascii_alphabetic())
                && scheme.len() > 1
                && chars.all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '.' | '-'))
        });
        Some(if is_scheme {
            LaunchTarget::Link(target.to_string())
        } else {
            LaunchTarget::Program(target.to_string())
        })
    }
}

impl LaunchTarget {
    /// The target as the file writes it.
    pub fn as_str(&self) -> &str {
        match self {
            LaunchTarget::Link(target) | LaunchTarget::Program(target) => target,
        }
    }
}

/// One launcher of the file: its name, what it opens, the arguments a
/// program gets, and whether the user shows it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LauncherEntry {
    pub name: LauncherName,
    pub target: LaunchTarget,
    /// Given to a program only, never to a link.
    pub args: Vec<String>,
    pub show: bool,
}

/// The file as it is written.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct LaunchersFile {
    launchers: Vec<EntryDto>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct EntryDto {
    name: String,
    target: String,
    #[serde(default)]
    args: Vec<String>,
    #[serde(default = "shown")]
    show: bool,
}

fn shown() -> bool {
    true
}

/// The launchers of the file at `path`, in its order. `Ok(None)` if there
/// is no file; an error if it cannot be read or is not a launchers file.
pub fn read_launchers(path: &Path) -> Result<Option<Vec<LauncherEntry>>, LaunchersFileError> {
    let text = match std::fs::read_to_string(path) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(LaunchersFileError::Unreadable(e.to_string())),
    };
    parse_launchers(&text).map(Some)
}

/// The launchers Plinth uses when there is no `launchers.json`, in this
/// order. A file, when there is one, replaces the whole list.
pub fn default_launchers() -> Vec<LauncherEntry> {
    const DEFAULTS: [(&str, &str); 13] = [
        ("browser", "https://www.google.com"),
        ("explorer", "explorer.exe"),
        ("calculator", "calc.exe"),
        ("discord", "discord://"),
        ("spotify", "spotify:"),
        ("steam", "steam://open/main"),
        ("battlenet", "battlenet://"),
        ("slack", "slack://open"),
        ("telegram", "tg://"),
        ("whatsapp", "whatsapp:"),
        ("onepassword", "onepassword:"),
        ("razer", "razer-synapse:"),
        ("gemini", "https://gemini.google.com"),
    ];
    DEFAULTS
        .iter()
        .map(|(name, target)| LauncherEntry {
            name: LauncherName::new(name).expect("a default launcher has a valid name"),
            target: LaunchTarget::parse(target).expect("a default launcher has a target"),
            args: Vec::new(),
            show: true,
        })
        .collect()
}

/// The launchers of a `launchers.json` text, in its order. A byte-order
/// mark at the start, as Windows PowerShell 5 writes one, is skipped.
fn parse_launchers(text: &str) -> Result<Vec<LauncherEntry>, LaunchersFileError> {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let file: LaunchersFile =
        serde_json::from_str(text).map_err(|e| LaunchersFileError::NotValid(e.to_string()))?;
    let mut entries: Vec<LauncherEntry> = Vec::with_capacity(file.launchers.len());
    for dto in file.launchers {
        let name = LauncherName::new(&dto.name).ok_or_else(|| LaunchersFileError::BadName {
            name: dto.name.clone(),
        })?;
        if entries.iter().any(|entry| entry.name == name) {
            return Err(LaunchersFileError::Twice { name });
        }
        let target = LaunchTarget::parse(&dto.target)
            .ok_or_else(|| LaunchersFileError::EmptyTarget { name: name.clone() })?;
        entries.push(LauncherEntry {
            name,
            target,
            args: dto.args,
            show: dto.show,
        });
    }
    Ok(entries)
}

/// The launchers the user has, `current` (Plinth's own list when there is no
/// file), with each of `proposed` after them: shown if its name is in
/// `accepted`, hidden if not. A proposed launcher whose name is already
/// there, or that is not a launcher, is left out, so the list stays one
/// `launchers.json` can hold.
pub fn merge_launchers(
    current: Option<Vec<LauncherEntry>>,
    proposed: &[ProposedLauncher],
    accepted: &[String],
) -> Vec<LauncherEntry> {
    let mut entries = current.unwrap_or_else(default_launchers);
    for launcher in proposed {
        let Some(name) = LauncherName::new(&launcher.name) else {
            continue;
        };
        let Some(target) = LaunchTarget::parse(&launcher.target) else {
            continue;
        };
        if entries.iter().any(|entry| entry.name == name) {
            continue;
        }
        let show = accepted.iter().any(|accepted| accepted == &launcher.name);
        entries.push(LauncherEntry {
            name,
            target,
            args: Vec::new(),
            show,
        });
    }
    entries
}

/// `entries` as the text of `launchers.json`, in their order: `args` only
/// when a launcher has them, and `show` always.
pub fn launchers_json(entries: &[LauncherEntry]) -> String {
    let file = WrittenFile {
        launchers: entries
            .iter()
            .map(|entry| WrittenEntry {
                name: entry.name.as_str(),
                target: entry.target.as_str(),
                args: &entry.args,
                show: entry.show,
            })
            .collect(),
    };
    let mut text = serde_json::to_string_pretty(&file).expect("launchers are JSON");
    text.push('\n');
    text
}

/// The file as [`launchers_json`] writes it.
#[derive(Serialize)]
struct WrittenFile<'a> {
    launchers: Vec<WrittenEntry<'a>>,
}

#[derive(Serialize)]
struct WrittenEntry<'a> {
    name: &'a str,
    target: &'a str,
    #[serde(skip_serializing_if = "<[String]>::is_empty")]
    args: &'a [String],
    show: bool,
}

/// How a launcher's target is opened, with its arguments.
pub type OpenTarget = Box<dyn Fn(&LaunchTarget, &[String]) -> Result<(), String> + Send + Sync>;

/// Whether a launcher's target is there to open on this computer.
pub type TargetAvailable = Box<dyn Fn(&LaunchTarget) -> bool + Send + Sync>;

/// Whether `target` is there to open, with `file_exists` saying whether a
/// path is a file and `scheme_registered` whether an application is
/// registered for a scheme, given in lower case:
/// - a program with a path (a `\` or a `/` in it), if the file exists;
/// - a bare program name (`calc.exe`), always: Windows looks for it;
/// - an `http` or `https` link, always: the browser opens it;
/// - a link with any other scheme, if an application is registered for it.
pub fn is_available_with(
    target: &LaunchTarget,
    file_exists: impl Fn(&str) -> bool,
    scheme_registered: impl Fn(&str) -> bool,
) -> bool {
    match target {
        LaunchTarget::Program(program) => !program.contains(['\\', '/']) || file_exists(program),
        LaunchTarget::Link(link) => {
            let scheme = link
                .split_once(':')
                .map_or(link.as_str(), |(scheme, _)| scheme)
                .to_ascii_lowercase();
            matches!(scheme.as_str(), "http" | "https") || scheme_registered(&scheme)
        }
    }
}

/// Why a launcher that is not shown does not open.
pub(crate) fn not_shown(name: &LauncherName) -> LaunchError {
    LaunchError::NotShown(name.clone())
}

/// `Launchers` over a list of entries: it shows the ones the user shows and
/// opens each with `open`.
pub struct TableLaunchers {
    entries: Vec<LauncherEntry>,
    open: OpenTarget,
    available: TargetAvailable,
}

impl TableLaunchers {
    pub fn new(entries: Vec<LauncherEntry>, open: OpenTarget, available: TargetAvailable) -> Self {
        Self {
            entries,
            open,
            available,
        }
    }

    /// The entries, in their order.
    pub fn entries(&self) -> &[LauncherEntry] {
        &self.entries
    }

    /// The entry `name` if the user shows it and its target is there.
    fn shown(&self, name: &LauncherName) -> Option<&LauncherEntry> {
        self.entries
            .iter()
            .find(|entry| &entry.name == name)
            .filter(|entry| entry.show && (self.available)(&entry.target))
    }
}

impl Launchers for TableLaunchers {
    fn shows(&self, name: &LauncherName) -> bool {
        self.shown(name).is_some()
    }

    fn names(&self) -> Vec<LauncherName> {
        self.entries
            .iter()
            .map(|entry| entry.name.clone())
            .collect()
    }

    fn launch(&self, name: &LauncherName) -> Result<(), LaunchError> {
        let entry = self.shown(name).ok_or_else(|| not_shown(name))?;
        (self.open)(&entry.target, &entry.args).map_err(|why| LaunchError::NotOpened {
            name: name.clone(),
            why,
        })
    }
}

/// `args` as one command line: each one in double quotes if it has a space
/// or is empty, and the rest as they are, one space apart.
pub fn command_line(args: &[String]) -> String {
    args.iter()
        .map(|arg| {
            if arg.is_empty() || arg.contains(char::is_whitespace) {
                format!("\"{arg}\"")
            } else {
                arg.clone()
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// `TableLaunchers` over `entries` that opens them as the running platform
/// does: on Windows through the shell (`launch_windows`); elsewhere it only
/// logs what it would open. A program path is there if the file exists; a
/// scheme, on Windows, if the registry has an application for it, and on
/// any other platform always.
pub fn platform_launchers(entries: Vec<LauncherEntry>) -> TableLaunchers {
    TableLaunchers::new(
        entries,
        Box::new(platform_open),
        Box::new(|target| {
            is_available_with(
                target,
                |path| Path::new(path).exists(),
                platform_scheme_registered,
            )
        }),
    )
}

#[cfg(target_os = "windows")]
fn platform_scheme_registered(scheme: &str) -> bool {
    crate::launch_windows::scheme_registered(scheme)
}

#[cfg(not(target_os = "windows"))]
fn platform_scheme_registered(_scheme: &str) -> bool {
    true
}

#[cfg(target_os = "windows")]
fn platform_open(target: &LaunchTarget, args: &[String]) -> Result<(), String> {
    crate::launch_windows::open(target, args)
}

#[cfg(not(target_os = "windows"))]
fn platform_open(target: &LaunchTarget, args: &[String]) -> Result<(), String> {
    eprintln!("plinth: would open {target:?} with {args:?}");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::streamdeck::LaunchKind;
    use std::sync::{Arc, Mutex};

    fn name(name: &str) -> LauncherName {
        LauncherName::new(name).unwrap()
    }

    fn link(target: &str) -> LaunchTarget {
        LaunchTarget::Link(target.to_string())
    }

    fn program(target: &str) -> LaunchTarget {
        LaunchTarget::Program(target.to_string())
    }

    /// A folder of its own for `test`, without a file in it.
    fn folder_for(test: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("plinth-launchers-{test}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn reads_the_launchers_file() {
        let dir = folder_for("reads");
        let path = dir.join(LAUNCHERS_FILE);
        std::fs::write(
            &path,
            r#"{ "launchers": [
                { "name": "notes", "target": "notepad.exe", "args": ["a b.txt", "-x"] },
                { "name": "discord", "target": "discord://", "show": false },
                { "name": "browser", "target": "https://www.example.com" }
            ] }"#,
        )
        .unwrap();

        let read = read_launchers(&path);
        std::fs::remove_dir_all(&dir).unwrap();

        assert_eq!(
            read.unwrap(),
            Some(vec![
                LauncherEntry {
                    name: name("notes"),
                    target: program("notepad.exe"),
                    args: vec!["a b.txt".into(), "-x".into()],
                    show: true,
                },
                LauncherEntry {
                    name: name("discord"),
                    target: link("discord://"),
                    args: vec![],
                    show: false,
                },
                LauncherEntry {
                    name: name("browser"),
                    target: link("https://www.example.com"),
                    args: vec![],
                    show: true,
                },
            ])
        );
        assert_eq!(parse_launchers(r#"{ "launchers": [] }"#).unwrap(), vec![]);
    }

    /// Windows PowerShell 5 and Notepad's "UTF-8 with BOM" start the file
    /// with a byte-order mark: it is read as if it were not there.
    #[test]
    fn a_file_with_a_byte_order_mark_is_read() {
        let dir = folder_for("bom");
        let path = dir.join(LAUNCHERS_FILE);
        std::fs::write(
            &path,
            "\u{feff}{ \"launchers\": [ { \"name\": \"browser\", \"target\": \"https://example.com\" } ] }",
        )
        .unwrap();

        let read = read_launchers(&path);
        std::fs::remove_dir_all(&dir).unwrap();

        assert_eq!(
            read.unwrap(),
            Some(vec![LauncherEntry {
                name: name("browser"),
                target: link("https://example.com"),
                args: vec![],
                show: true,
            }])
        );
    }

    #[test]
    fn a_missing_file_is_none() {
        let dir = folder_for("missing");
        let read = read_launchers(&dir.join(LAUNCHERS_FILE));
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!(read.unwrap(), None);
    }

    #[test]
    fn a_launchers_file_error_says_why_in_english() {
        use LaunchersFileError::*;
        for (error, says) in [
            (
                Unreadable("Access is denied. (os error 5)".into()),
                "launchers.json cannot be read: Access is denied. (os error 5)",
            ),
            (
                NotValid("expected value at line 1 column 1".into()),
                "launchers.json is not valid: expected value at line 1 column 1",
            ),
            (
                BadName {
                    name: "Discord".into(),
                },
                "launchers.json: `Discord` is not a launcher name: 1 to 32 lower-case letters, \
                 digits, `_` or `-`, starting with a letter or a digit",
            ),
            (
                Twice {
                    name: name("notes"),
                },
                "launchers.json: the launcher `notes` is there twice",
            ),
            (
                EmptyTarget {
                    name: name("steam"),
                },
                "launchers.json: the launcher `steam` has an empty target",
            ),
        ] {
            assert_eq!(error.to_string(), says, "{error:?}");
        }
    }

    /// A file that is there and is not one that can be read: a folder.
    #[test]
    fn an_unreadable_file_says_what_the_system_says() {
        let dir = folder_for("unreadable");
        let path = dir.join(LAUNCHERS_FILE);
        std::fs::create_dir(&path).unwrap();
        let why = std::fs::read_to_string(&path).unwrap_err();

        let read = read_launchers(&path).map_err(|e| e.to_string());
        std::fs::remove_dir_all(&dir).unwrap();

        assert_eq!(read, Err(format!("launchers.json cannot be read: {why}")));
    }

    #[test]
    fn a_bad_file_is_an_error() {
        for (text, says) in [
            (r#"{ "launchers": [ "#, "is not valid"),
            (r#"{ "launcher": [] }"#, "is not valid"),
            (
                r#"{ "launchers": [ { "name": "a", "target": "a.exe", "icon": "a.png" } ] }"#,
                "is not valid",
            ),
            (
                r#"{ "launchers": [ { "name": "a", "target": "a.exe" },
                    { "name": "a", "target": "b.exe" } ] }"#,
                "`a` is there twice",
            ),
            (
                r#"{ "launchers": [ { "name": "Discord", "target": "discord://" } ] }"#,
                "`Discord` is not a launcher name",
            ),
            (
                r#"{ "launchers": [ { "name": "a", "target": "" } ] }"#,
                "`a` has an empty target",
            ),
        ] {
            let error = parse_launchers(text).expect_err(text).to_string();
            assert!(error.contains(says), "{text}: {error}");
            assert!(error.starts_with("launchers.json"), "{text}: {error}");
        }
    }

    #[test]
    fn a_target_is_a_link_or_a_program() {
        for target in [
            "discord://",
            "spotify:",
            "https://x",
            "steam://open/main",
            "ms-settings:",
        ] {
            assert_eq!(LaunchTarget::parse(target), Some(link(target)), "{target}");
        }
        for target in [
            r"C:\a.exe",
            "calc.exe",
            "D:/x.lnk",
            r"\\server\share\a.exe",
            "1x:y",
        ] {
            assert_eq!(
                LaunchTarget::parse(target),
                Some(program(target)),
                "{target}"
            );
        }
        assert_eq!(LaunchTarget::parse(""), None);
    }

    /// What a fake `open` was asked to open, in order.
    type Opened = Arc<Mutex<Vec<(LaunchTarget, Vec<String>)>>>;

    /// A `TableLaunchers` over `entries` whose `open` takes note and
    /// answers `answer`.
    fn table(entries: Vec<LauncherEntry>, answer: Result<(), String>) -> (TableLaunchers, Opened) {
        let opened: Opened = Arc::default();
        let seen = Arc::clone(&opened);
        let table = TableLaunchers::new(
            entries,
            Box::new(move |target, args| {
                seen.lock().unwrap().push((target.clone(), args.to_vec()));
                answer.clone()
            }),
            Box::new(|_| true),
        );
        (table, opened)
    }

    fn entry(launcher: &str, target: LaunchTarget, args: &[&str], show: bool) -> LauncherEntry {
        LauncherEntry {
            name: name(launcher),
            target,
            args: args.iter().map(|arg| arg.to_string()).collect(),
            show,
        }
    }

    #[test]
    fn table_launchers_shows_and_opens() {
        let (launchers, opened) = table(
            vec![
                entry("notes", program("notepad.exe"), &["a.txt"], true),
                entry("discord", link("discord://"), &[], true),
                entry("hidden", program("calc.exe"), &[], false),
            ],
            Ok(()),
        );
        assert!(launchers.shows(&name("notes")));
        assert!(launchers.shows(&name("discord")));
        assert!(!launchers.shows(&name("hidden")));
        assert!(!launchers.shows(&name("music")));

        launchers.launch(&name("notes")).unwrap();
        launchers.launch(&name("discord")).unwrap();
        assert!(launchers.launch(&name("hidden")).is_err());
        assert!(launchers.launch(&name("music")).is_err());
        assert_eq!(
            *opened.lock().unwrap(),
            vec![
                (program("notepad.exe"), vec!["a.txt".to_string()]),
                (link("discord://"), vec![]),
            ]
        );

        // What `open` answers is the launch's error, with its name.
        let (failing, _) = table(
            vec![entry("notes", program("notepad.exe"), &[], true)],
            Err("not found".into()),
        );
        assert_eq!(
            failing.launch(&name("notes")).unwrap_err().to_string(),
            "notes could not be opened: not found"
        );
        // One that is not shown says so, whatever `open` would answer.
        assert_eq!(
            failing.launch(&name("music")).unwrap_err().to_string(),
            "no launcher `music` is shown"
        );
    }

    /// Whether `target` is available when the files that exist are `files`
    /// and the schemes registered are `schemes`.
    fn available(target: LaunchTarget, files: &[&str], schemes: &[&str]) -> bool {
        is_available_with(
            &target,
            |path| files.contains(&path),
            |scheme| schemes.contains(&scheme),
        )
    }

    #[test]
    fn a_missing_program_is_not_available() {
        for path in [r"C:\Games\a.exe", "D:/tools/a.lnk", r"\\server\share\a.exe"] {
            assert!(!available(program(path), &[], &[]), "{path}");
            assert!(available(program(path), &[path], &[]), "{path}");
        }
    }

    #[test]
    fn a_bare_program_name_is_available() {
        for name in ["calc.exe", "notepad", "explorer.exe"] {
            assert!(available(program(name), &[], &[]), "{name}");
        }
    }

    #[test]
    fn http_links_are_always_available() {
        for link_target in [
            "https://www.example.com",
            "http://x",
            "HTTPS://X",
            "Http://x",
        ] {
            assert!(available(link(link_target), &[], &[]), "{link_target}");
        }
    }

    #[test]
    fn a_scheme_needs_its_handler() {
        assert!(available(link("discord://"), &[], &["discord"]));
        assert!(!available(link("discord://"), &[], &["steam"]));
        assert!(!available(link("discord://"), &["discord://"], &[]));
        // The scheme is asked for in lower case, whatever the target says.
        assert!(available(link("Discord://"), &[], &["discord"]));
        assert!(available(link("STEAM://open/main"), &[], &["steam"]));
        assert!(available(link("ms-settings:"), &[], &["ms-settings"]));
        // `https` is a link, but not the scheme `httpsx`.
        assert!(!available(link("httpsx://a"), &[], &[]));
    }

    #[test]
    fn shows_needs_show_and_availability() {
        let launchers = TableLaunchers::new(
            vec![
                entry("there", program("there.exe"), &[], true),
                entry("missing", program("missing.exe"), &[], true),
                entry("hidden", program("there.exe"), &[], false),
            ],
            Box::new(|_, _| Ok(())),
            Box::new(|target| target == &program("there.exe")),
        );
        assert!(launchers.shows(&name("there")));
        assert!(!launchers.shows(&name("missing")));
        assert!(!launchers.shows(&name("hidden")));
        assert!(!launchers.shows(&name("undefined")));
        assert!(launchers.launch(&name("there")).is_ok());
        assert!(launchers.launch(&name("missing")).is_err());
    }

    #[test]
    fn the_default_launchers() {
        let defaults: Vec<(String, LaunchTarget, Vec<String>, bool)> = default_launchers()
            .into_iter()
            .map(|entry| (entry.name.to_string(), entry.target, entry.args, entry.show))
            .collect();
        let expected: Vec<(String, LaunchTarget, Vec<String>, bool)> = [
            ("browser", link("https://www.google.com")),
            ("explorer", program("explorer.exe")),
            ("calculator", program("calc.exe")),
            ("discord", link("discord://")),
            ("spotify", link("spotify:")),
            ("steam", link("steam://open/main")),
            ("battlenet", link("battlenet://")),
            ("slack", link("slack://open")),
            ("telegram", link("tg://")),
            ("whatsapp", link("whatsapp:")),
            ("onepassword", link("onepassword:")),
            ("razer", link("razer-synapse:")),
            ("gemini", link("https://gemini.google.com")),
        ]
        .into_iter()
        .map(|(name, target)| (name.to_string(), target, Vec::new(), true))
        .collect();
        assert_eq!(defaults, expected);
    }

    fn proposed(name: &str, target: &str, kind: LaunchKind) -> ProposedLauncher {
        ProposedLauncher {
            name: name.into(),
            target: target.into(),
            kind,
        }
    }

    /// A link and a program, as a profile proposes them.
    fn two_proposed() -> Vec<ProposedLauncher> {
        vec![
            proposed("elgato-com", "https://elgato.com", LaunchKind::Link),
            proposed("obs64", r"C:\Tools\obs64.exe", LaunchKind::Program),
        ]
    }

    #[test]
    fn without_a_file_the_proposed_go_after_plinth_s_own_list() {
        let merged = merge_launchers(None, &two_proposed(), &["obs64".to_string()]);
        let mut expected = default_launchers();
        expected.push(entry("elgato-com", link("https://elgato.com"), &[], false));
        expected.push(entry("obs64", program(r"C:\Tools\obs64.exe"), &[], true));
        assert_eq!(merged, expected);
    }

    #[test]
    fn with_a_file_the_proposed_go_after_what_it_has() {
        let mine = vec![
            entry("notes", program("notepad.exe"), &["todo.txt"], true),
            entry("discord", link("discord://"), &[], false),
        ];
        let merged = merge_launchers(
            Some(mine.clone()),
            &two_proposed(),
            &["elgato-com".to_string(), "obs64".to_string()],
        );
        let mut expected = mine;
        expected.push(entry("elgato-com", link("https://elgato.com"), &[], true));
        expected.push(entry("obs64", program(r"C:\Tools\obs64.exe"), &[], true));
        assert_eq!(merged, expected);

        // None ticked: every proposed one is there, hidden.
        let hidden = merge_launchers(Some(Vec::new()), &two_proposed(), &[]);
        assert_eq!(
            hidden.iter().map(|entry| entry.show).collect::<Vec<_>>(),
            [false, false]
        );
        // A name already there, or not a launcher name, is not added again.
        let taken = merge_launchers(
            Some(vec![entry("obs64", program("obs.exe"), &[], true)]),
            &[
                proposed("obs64", r"C:\Tools\obs64.exe", LaunchKind::Program),
                proposed("Not A Name", "https://x.com", LaunchKind::Link),
            ],
            &["obs64".to_string()],
        );
        assert_eq!(taken, vec![entry("obs64", program("obs.exe"), &[], true)]);
    }

    #[test]
    fn the_file_written_reads_back_the_same() {
        let mut entries = merge_launchers(None, &two_proposed(), &["elgato-com".to_string()]);
        entries.push(entry(
            "notes",
            program(r"C:\Program Files\Notes\notes.exe"),
            &["a b.txt", "\"quoted\""],
            false,
        ));
        let text = launchers_json(&entries);
        assert_eq!(
            parse_launchers(&text).map_err(|e| e.to_string()),
            Ok(entries)
        );
        assert!(text.ends_with("}\n"), "{text}");
        // `args` only when there are some, `show` always.
        let first: serde_json::Value = serde_json::from_str(&text).unwrap();
        assert_eq!(
            first["launchers"][0],
            serde_json::json!({ "name": "browser", "target": "https://www.google.com", "show": true })
        );
        assert_eq!(first["launchers"][14]["show"], false);
        assert_eq!(
            first["launchers"][15]["args"],
            serde_json::json!(["a b.txt", "\"quoted\""])
        );
    }

    #[test]
    fn args_are_quoted_where_they_have_spaces() {
        let args: Vec<String> = ["-a", "two words", "", "x"]
            .iter()
            .map(|arg| arg.to_string())
            .collect();
        assert_eq!(command_line(&args), r#"-a "two words" "" x"#);
        assert_eq!(command_line(&[]), "");
    }

    #[test]
    fn every_launcher_is_named_in_the_order_of_the_list() {
        let launchers = TableLaunchers::new(
            vec![
                entry("notes", program("there.exe"), &[], true),
                entry("missing", program("missing.exe"), &[], true),
                entry("browser", program("there.exe"), &[], false),
                entry("discord", program("there.exe"), &[], true),
            ],
            Box::new(|_, _| Ok(())),
            Box::new(|target| target == &program("there.exe")),
        );
        // Those that are not shown too: hidden, or not on this computer.
        let all = ["notes", "missing", "browser", "discord"].map(name);
        assert_eq!(launchers.names(), all);
        let shown: Vec<LauncherName> = launchers
            .names()
            .into_iter()
            .filter(|name| launchers.shows(name))
            .collect();
        assert_eq!(shown, ["notes", "discord"].map(name));
    }

    #[test]
    fn without_launchers_none_is_named() {
        assert!(plinth_application::NoLaunchers.names().is_empty());
        assert!(table(Vec::new(), Ok(())).0.names().is_empty());
    }
}
