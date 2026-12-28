//! The template of each application: which one is in use, from what is in
//! front of the user, and the template that goes with it. Nothing here asks
//! the system or touches the panel.

use std::time::{Duration, Instant};

/// How long something has to stay in front before the panel follows it: a
/// window that only passes by changes nothing.
pub const STEADY: Duration = Duration::from_millis(500);

/// A program, by the name of its file in lower case (`enshrouded.exe`), so it
/// is the same one after an update that moves it to another folder.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct AppName(String);

impl AppName {
    /// The program of the path or file name `file`. `None` without a name.
    pub fn new(file: &str) -> Option<Self> {
        let name = file.rsplit(['\\', '/']).next().unwrap_or_default().trim();
        (!name.is_empty()).then(|| Self(name.to_lowercase()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// One run of a program. The system uses the numbers of the processes again,
/// so the time it started tells two of them apart; 0 when it cannot be read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Run {
    pub pid: u32,
    pub started: u64,
}

/// The application of the window in front.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FrontApp {
    pub name: AppName,
    pub run: Run,
}

/// What is in front of the user.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Front {
    App(FrontApp),
    /// The desktop: no application is in use.
    Desktop,
    /// Something the user goes through to do something else, such as the
    /// taskbar or Plinth itself: the last application is still in use.
    Passing,
}

/// The template of an application.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Association {
    pub app: AppName,
    /// How the application is called, for people.
    pub label: String,
    /// The template's key, as the panel's saved one.
    pub template: String,
}

/// An application that is open, for the user to pick.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpenApp {
    pub app: AppName,
    /// What the program says it is called, for people.
    pub label: String,
    /// What is written on its window.
    pub title: String,
}

/// The associations, and the application in use.
#[derive(Debug)]
pub struct AppFollow {
    associations: Vec<Association>,
    current: Option<FrontApp>,
    /// What would take the place of `current`, and since when it is there.
    candidate: Option<(Option<FrontApp>, Instant)>,
}

impl AppFollow {
    /// With no application in use.
    pub fn new(associations: Vec<Association>) -> Self {
        Self {
            associations,
            current: None,
            candidate: None,
        }
    }

    pub fn associations(&self) -> &[Association] {
        &self.associations
    }

    pub fn set_associations(&mut self, associations: Vec<Association>) {
        self.associations = associations;
    }

    /// The run of the application in use, with a template or not.
    pub fn last_run(&self) -> Option<&Run> {
        self.current.as_ref().map(|app| &app.run)
    }

    /// Takes what is in front at `now`, and whether [`AppFollow::last_run`]
    /// is still running. Something else has to be there for [`STEADY`], with
    /// nothing in between, to take the place of the application in use; what
    /// passes leaves it, unless it has closed. Returns whether the
    /// application in use changed, another run of the same one included.
    pub fn see(&mut self, front: Front, last_is_running: bool, now: Instant) -> bool {
        let seen = match front {
            Front::App(app) => Some(app),
            Front::Desktop => None,
            Front::Passing if last_is_running => self.current.clone(),
            Front::Passing => None,
        };
        if seen == self.current {
            self.candidate = None;
            return false;
        }
        let since = match &self.candidate {
            Some((candidate, since)) if *candidate == seen => *since,
            _ => now,
        };
        if now.duration_since(since) < STEADY {
            self.candidate = Some((seen, since));
            return false;
        }
        self.candidate = None;
        self.current = seen;
        true
    }

    /// The association of the application in use, if it has one.
    pub fn owner(&self) -> Option<&Association> {
        let current = self.current.as_ref()?;
        self.associations.iter().find(|a| a.app == current.name)
    }

    /// The key of the template the application in use asks for.
    pub fn wanted(&self) -> Option<&str> {
        self.owner().map(|a| a.template.as_str())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn name(file: &str) -> AppName {
        AppName::new(file).expect("the program has a name")
    }

    /// The program `file` in front, in the run `pid`.
    fn app(file: &str, pid: u32) -> Front {
        Front::App(FrontApp {
            name: name(file),
            run: run(pid),
        })
    }

    /// The run `pid`, started at a time of its own.
    fn run(pid: u32) -> Run {
        Run {
            pid,
            started: 1000 + u64::from(pid),
        }
    }

    fn association(file: &str, label: &str, template: &str) -> Association {
        Association {
            app: name(file),
            label: label.into(),
            template: template.into(),
        }
    }

    /// The game has `mist/` and the chat `builtin:desktop/`.
    fn follow() -> AppFollow {
        AppFollow::new(vec![
            association("game.exe", "The game", "mist/"),
            association("chat.exe", "The chat", "builtin:desktop/"),
        ])
    }

    /// Looks at what is in front at given milliseconds from the start.
    struct Looks {
        follow: AppFollow,
        start: Instant,
    }

    impl Looks {
        fn new() -> Self {
            Self {
                follow: follow(),
                start: Instant::now(),
            }
        }

        /// A look at `ms`, with the last application still open.
        fn at(&mut self, ms: u64, front: Front) -> bool {
            self.look(ms, front, true)
        }

        /// A look at `ms`, with the last application closed.
        fn at_closed(&mut self, ms: u64, front: Front) -> bool {
            self.look(ms, front, false)
        }

        fn look(&mut self, ms: u64, front: Front, last_is_running: bool) -> bool {
            let now = self.start + Duration::from_millis(ms);
            self.follow.see(front, last_is_running, now)
        }

        /// The game, in the run 7, ruling since 500 ms.
        fn in_game() -> Self {
            let mut looks = Self::new();
            assert!(!looks.at(0, app("game.exe", 7)));
            assert!(looks.at(500, app("game.exe", 7)));
            looks
        }
    }

    #[test]
    fn an_app_rules_after_half_a_second() {
        assert_eq!(STEADY, Duration::from_millis(500));
        let mut looks = Looks::new();
        assert_eq!(looks.follow.last_run(), None);
        assert_eq!(looks.follow.wanted(), None);

        assert!(!looks.at(0, app("game.exe", 7)));
        assert!(!looks.at(100, app("game.exe", 7)));
        assert!(!looks.at(499, app("game.exe", 7)));
        assert_eq!(looks.follow.wanted(), None);
        assert_eq!(looks.follow.last_run(), None);

        assert!(looks.at(500, app("game.exe", 7)));
        assert_eq!(looks.follow.wanted(), Some("mist/"));
        assert_eq!(
            looks.follow.owner(),
            Some(&association("game.exe", "The game", "mist/"))
        );
        assert_eq!(looks.follow.last_run(), Some(&run(7)));

        // It is told once.
        assert!(!looks.at(600, app("game.exe", 7)));
        assert!(!looks.at(5000, app("game.exe", 7)));
        assert_eq!(looks.follow.wanted(), Some("mist/"));
    }

    #[test]
    fn a_glance_changes_nothing() {
        let mut looks = Looks::in_game();
        // Another one with a template, one without and the desktop, each in
        // front for 400 ms.
        for (at, glance) in [
            (1000, app("chat.exe", 8)),
            (2000, app("browser.exe", 9)),
            (3000, Front::Desktop),
        ] {
            assert!(!looks.at(at, glance.clone()), "{glance:?}");
            assert!(!looks.at(at + 400, glance.clone()), "{glance:?}");
            assert!(!looks.at(at + 500, app("game.exe", 7)), "{glance:?}");
            assert!(!looks.at(at + 999, app("game.exe", 7)), "{glance:?}");
            assert_eq!(looks.follow.wanted(), Some("mist/"), "{glance:?}");
            assert_eq!(looks.follow.last_run(), Some(&run(7)), "{glance:?}");
        }
    }

    #[test]
    fn a_reading_in_between_starts_the_count_again() {
        // Another application, the one that rules, the desktop and something
        // that passes: each cuts the count of the chat.
        for between in [
            app("browser.exe", 9),
            app("game.exe", 7),
            Front::Desktop,
            Front::Passing,
        ] {
            let mut looks = Looks::in_game();
            assert!(!looks.at(1000, app("chat.exe", 8)), "{between:?}");
            assert!(!looks.at(1300, between.clone()), "{between:?}");
            assert!(!looks.at(1400, app("chat.exe", 8)), "{between:?}");
            // Half a second from the first time it was seen, not from this one.
            assert!(!looks.at(1500, app("chat.exe", 8)), "{between:?}");
            assert!(!looks.at(1899, app("chat.exe", 8)), "{between:?}");
            assert_eq!(looks.follow.wanted(), Some("mist/"), "{between:?}");
            assert!(looks.at(1900, app("chat.exe", 8)), "{between:?}");
            assert_eq!(
                looks.follow.wanted(),
                Some("builtin:desktop/"),
                "{between:?}"
            );
        }
    }

    #[test]
    fn a_new_run_of_the_same_app_counts() {
        let mut looks = Looks::in_game();
        // Opened again, as another process.
        assert!(!looks.at(1000, app("game.exe", 8)));
        assert!(!looks.at(1499, app("game.exe", 8)));
        assert_eq!(looks.follow.last_run(), Some(&run(7)));
        assert!(looks.at(1500, app("game.exe", 8)));
        assert_eq!(looks.follow.last_run(), Some(&run(8)));
        assert_eq!(looks.follow.wanted(), Some("mist/"));

        // With the `pid` it had, which the system gave again.
        let again = Run {
            pid: 8,
            started: 9999,
        };
        let front = Front::App(FrontApp {
            name: name("game.exe"),
            run: again,
        });
        assert!(!looks.at(2000, front.clone()));
        assert!(looks.at(2500, front));
        assert_eq!(looks.follow.last_run(), Some(&again));
        assert_eq!(looks.follow.wanted(), Some("mist/"));
    }

    #[test]
    fn what_passes_keeps_the_last_app() {
        let mut looks = Looks::in_game();
        for ms in [1000, 1500, 2000, 60_000] {
            assert!(!looks.at(ms, Front::Passing), "{ms}");
            assert_eq!(looks.follow.wanted(), Some("mist/"), "{ms}");
            assert_eq!(looks.follow.last_run(), Some(&run(7)), "{ms}");
        }
        // Back in the game, nothing changed.
        assert!(!looks.at(61_000, app("game.exe", 7)));
        assert!(!looks.at(62_000, app("game.exe", 7)));

        // Before any application has ruled there is none to keep.
        let mut looks = Looks::new();
        for ms in [0, 500, 1000] {
            assert!(!looks.at_closed(ms, Front::Passing), "{ms}");
        }
        assert_eq!(looks.follow.wanted(), None);
        assert_eq!(looks.follow.last_run(), None);
    }

    #[test]
    fn a_closed_app_behind_the_taskbar_stops_ruling() {
        let mut looks = Looks::in_game();
        assert!(!looks.at(1000, Front::Passing));
        // Closed while the taskbar was in front: that needs its time too,
        // from when it was first seen closed.
        assert!(!looks.at_closed(2000, Front::Passing));
        assert!(!looks.at_closed(2499, Front::Passing));
        assert_eq!(looks.follow.wanted(), Some("mist/"));
        assert!(looks.at_closed(2500, Front::Passing));
        assert_eq!(looks.follow.wanted(), None);
        assert_eq!(looks.follow.owner(), None);
        assert!(!looks.at_closed(2600, Front::Passing));
        assert!(!looks.at_closed(4000, Front::Passing));

        // Opened again, it rules again.
        assert!(!looks.at(5000, app("game.exe", 8)));
        assert!(looks.at(5500, app("game.exe", 8)));
        assert_eq!(looks.follow.wanted(), Some("mist/"));
    }

    #[test]
    fn the_desktop_rules_nothing() {
        // Nothing rules at the start, so the desktop changes nothing.
        let mut looks = Looks::new();
        assert!(!looks.at(0, Front::Desktop));
        assert!(!looks.at(500, Front::Desktop));
        assert_eq!(looks.follow.wanted(), None);

        let mut looks = Looks::in_game();
        assert!(!looks.at(1000, Front::Desktop));
        assert!(!looks.at(1499, Front::Desktop));
        assert_eq!(looks.follow.wanted(), Some("mist/"));
        assert!(looks.at(1500, Front::Desktop));
        assert_eq!(looks.follow.wanted(), None);
        assert_eq!(looks.follow.owner(), None);
        assert!(!looks.at(1600, Front::Desktop));

        // The taskbar over the desktop does not bring back the game, which
        // is still open.
        assert!(!looks.at(2000, Front::Passing));
        assert!(!looks.at(3000, Front::Passing));
        assert_eq!(looks.follow.wanted(), None);

        // The game does.
        assert!(!looks.at(4000, app("game.exe", 7)));
        assert!(looks.at(4500, app("game.exe", 7)));
        assert_eq!(looks.follow.wanted(), Some("mist/"));
    }

    #[test]
    fn another_app_with_its_own_takes_over() {
        let mut looks = Looks::in_game();
        assert!(!looks.at(1000, app("chat.exe", 8)));
        assert!(looks.at(1500, app("chat.exe", 8)));
        assert_eq!(looks.follow.wanted(), Some("builtin:desktop/"));
        assert_eq!(
            looks.follow.owner(),
            Some(&association("chat.exe", "The chat", "builtin:desktop/"))
        );
        assert_eq!(looks.follow.last_run(), Some(&run(8)));
    }

    #[test]
    fn an_app_without_its_own_rules_with_none() {
        let mut looks = Looks::in_game();
        assert!(!looks.at(1000, app("browser.exe", 9)));
        assert!(looks.at(1500, app("browser.exe", 9)));
        assert_eq!(looks.follow.wanted(), None);
        assert_eq!(looks.follow.owner(), None);
        // It is the one asked about, though.
        assert_eq!(looks.follow.last_run(), Some(&run(9)));

        // Behind the taskbar it is still the last one, not the game.
        assert!(!looks.at(2000, Front::Passing));
        assert!(!looks.at(3000, Front::Passing));
        assert_eq!(looks.follow.wanted(), None);
        assert_eq!(looks.follow.last_run(), Some(&run(9)));
    }

    #[test]
    fn new_associations_count_for_the_app_that_rules() {
        let mut looks = Looks::in_game();
        let fog = association("game.exe", "The game", "fog/");
        looks.follow.set_associations(vec![fog.clone()]);
        assert_eq!(looks.follow.associations(), std::slice::from_ref(&fog));
        assert_eq!(looks.follow.owner(), Some(&fog));
        assert_eq!(looks.follow.wanted(), Some("fog/"));
        assert_eq!(looks.follow.last_run(), Some(&run(7)));
        // The same application rules.
        assert!(!looks.at(1000, app("game.exe", 7)));
        assert!(!looks.at(1500, app("game.exe", 7)));

        looks.follow.set_associations(Vec::new());
        assert_eq!(looks.follow.associations(), []);
        assert_eq!(looks.follow.owner(), None);
        assert_eq!(looks.follow.wanted(), None);
        assert_eq!(looks.follow.last_run(), Some(&run(7)));
    }

    #[test]
    fn an_app_is_its_file_name() {
        for file in [
            "enshrouded.exe",
            "Enshrouded.EXE",
            r"C:\Games\Enshrouded\enshrouded.exe",
            // Another folder, as after an update, and the other separator.
            r"D:\Apps\enshrouded-1.2\Enshrouded.exe",
            "D:/Apps/Enshrouded.exe",
            r"D:/Apps\bin/Enshrouded.exe",
        ] {
            let app = AppName::new(file);
            assert_eq!(
                app.as_ref().map(AppName::as_str),
                Some("enshrouded.exe"),
                "{file}"
            );
            assert_eq!(app, Some(name("enshrouded.exe")), "{file}");
        }
        assert_ne!(name("enshrouded.exe"), name("enshrouded_server.exe"));
        for file in ["", r"C:\Games\", "C:/Games/", r"\", "/"] {
            assert_eq!(AppName::new(file), None, "{file:?}");
        }
    }
}
