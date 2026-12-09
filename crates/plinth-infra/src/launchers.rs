//! `Launchers` from `launchers.json`, next to `prefs.json` in
//! `dirs::config_dir()/plinth/`: what each name a template's
//! `app.launch:<name>` points to opens. Plinth reads the file at startup and
//! with "Reload templates", and never writes it.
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
use serde::Deserialize;

/// The file's name, in the folder of `prefs.json`.
pub const LAUNCHERS_FILE: &str = "launchers.json";

/// Where `launchers.json` is: `dirs::config_dir()/plinth/launchers.json`.
/// `None` when the system has no config folder.
pub fn launchers_path() -> Option<PathBuf> {
    dirs::config_dir().map(|dir| dir.join("plinth").join(LAUNCHERS_FILE))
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
pub fn read_launchers(path: &Path) -> Result<Option<Vec<LauncherEntry>>, LaunchError> {
    let text = match std::fs::read_to_string(path) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(LaunchError(format!("{LAUNCHERS_FILE} cannot be read: {e}"))),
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
fn parse_launchers(text: &str) -> Result<Vec<LauncherEntry>, LaunchError> {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let file: LaunchersFile = serde_json::from_str(text)
        .map_err(|e| LaunchError(format!("{LAUNCHERS_FILE} is not valid: {e}")))?;
    let mut entries: Vec<LauncherEntry> = Vec::with_capacity(file.launchers.len());
    for dto in file.launchers {
        let name = LauncherName::new(&dto.name).ok_or_else(|| {
            LaunchError(format!(
                "{LAUNCHERS_FILE}: `{}` is not a launcher name: 1 to 32 lower-case letters, \
                 digits, `_` or `-`, starting with a letter or a digit",
                dto.name
            ))
        })?;
        if entries.iter().any(|entry| entry.name == name) {
            return Err(LaunchError(format!(
                "{LAUNCHERS_FILE}: the launcher `{name}` is there twice"
            )));
        }
        let target = LaunchTarget::parse(&dto.target).ok_or_else(|| {
            LaunchError(format!(
                "{LAUNCHERS_FILE}: the launcher `{name}` has an empty target"
            ))
        })?;
        entries.push(LauncherEntry {
            name,
            target,
            args: dto.args,
            show: dto.show,
        });
    }
    Ok(entries)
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

    fn launch(&self, name: &LauncherName) -> Result<(), LaunchError> {
        let entry = self
            .shown(name)
            .ok_or_else(|| LaunchError(format!("no launcher `{name}` is shown")))?;
        (self.open)(&entry.target, &entry.args)
            .map_err(|e| LaunchError(format!("`{name}` did not open: {e}")))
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
            let error = parse_launchers(text).expect_err(text);
            assert!(error.0.contains(says), "{text}: {}", error.0);
            assert!(error.0.starts_with(LAUNCHERS_FILE), "{text}: {}", error.0);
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
            failing.launch(&name("notes")).unwrap_err().0,
            "`notes` did not open: not found"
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

    #[test]
    fn args_are_quoted_where_they_have_spaces() {
        let args: Vec<String> = ["-a", "two words", "", "x"]
            .iter()
            .map(|arg| arg.to_string())
            .collect();
        assert_eq!(command_line(&args), r#"-a "two words" "" x"#);
        assert_eq!(command_line(&[]), "");
    }
}
