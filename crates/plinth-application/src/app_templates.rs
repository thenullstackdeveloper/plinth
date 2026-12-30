//! The template of each application: which one is in use, from what is in
//! front of the user, and the template that goes with it. Nothing here asks
//! the system or touches the panel.

use std::collections::BTreeMap;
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

/// Whether to put another template on the panel in an application that has
/// its own: the user picked it by hand, and the panel asks before anything
/// changes. The three templates are keys.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Question {
    pub id: u64,
    /// The application in use, as people call it.
    pub app: String,
    /// The template it has.
    pub uses: String,
    /// The one on the panel, which stays unless the user says otherwise.
    pub on_panel: String,
    /// The one the user picked.
    pub asked: String,
}

/// The associations, the application in use, and what the user picked by
/// hand in it.
#[derive(Debug)]
pub struct AppFollow {
    associations: Vec<Association>,
    current: Option<FrontApp>,
    /// The template the user kept in each application, by its process, for as
    /// long as that run of it lasts.
    kept: BTreeMap<u32, (FrontApp, String)>,
    question: Option<Question>,
    /// How many questions there have been: the last one's id.
    asked: u64,
    /// What would take the place of `current`, and since when it is there.
    candidate: Option<(Option<FrontApp>, Instant)>,
}

fn rename(template: &mut String, from: &str, to: &str) {
    if template == from {
        *template = to.to_string();
    }
}

impl AppFollow {
    /// With no application in use.
    pub fn new(associations: Vec<Association>) -> Self {
        Self {
            associations,
            current: None,
            kept: BTreeMap::new(),
            question: None,
            asked: 0,
            candidate: None,
        }
    }

    pub fn associations(&self) -> &[Association] {
        &self.associations
    }

    /// Takes `associations` in place of those there were. An application
    /// whose template is another one now, or none, forgets what was kept by
    /// hand in it, and what was being asked.
    pub fn set_associations(&mut self, associations: Vec<Association>) {
        let template = |all: &[Association], app: &AppName| {
            let found = all.iter().find(|a| a.app == *app);
            found.map(|a| a.template.clone())
        };
        let same = |app: &FrontApp| {
            template(&self.associations, &app.name) == template(&associations, &app.name)
        };
        self.kept.retain(|_, (app, _)| same(app));
        if !self.current.as_ref().is_some_and(same) {
            self.question = None;
        }
        self.associations = associations;
    }

    /// Everything that has the template `from` has `to` now, which took its
    /// place: the applications, what was kept by hand in them and what is
    /// being asked.
    pub fn rename_template(&mut self, from: &str, to: &str) {
        for association in &mut self.associations {
            rename(&mut association.template, from, to);
        }
        self.rename_kept(from, to);
    }

    /// The same, but the applications go on with `from`.
    pub fn rename_kept(&mut self, from: &str, to: &str) {
        for (_, template) in self.kept.values_mut() {
            rename(template, from, to);
        }
        if let Some(question) = &mut self.question {
            for template in [
                &mut question.uses,
                &mut question.on_panel,
                &mut question.asked,
            ] {
                rename(template, from, to);
            }
        }
    }

    /// The template `key` is no more: what was kept by hand with it is not, and
    /// a question that names it goes.
    pub fn forget_template(&mut self, key: &str) {
        self.kept.retain(|_, (_, template)| template != key);
        self.question.take_if(|question| {
            [&question.uses, &question.on_panel, &question.asked]
                .into_iter()
                .any(|named| named == key)
        });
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
        self.question = None;
        self.current = seen;
        true
    }

    /// The association of the application in use, if it has one.
    pub fn owner(&self) -> Option<&Association> {
        let current = self.current.as_ref()?;
        self.associations.iter().find(|a| a.app == current.name)
    }

    /// The key of the template for the application in use: the one kept by
    /// hand in this run of it, or its own. None if it has none of its own.
    pub fn wanted(&self) -> Option<&str> {
        let owner = self.owner()?;
        let current = self.current.as_ref()?;
        let kept = self.kept.get(&current.run.pid);
        Some(match kept {
            Some((app, template)) if app == current => template,
            _ => &owner.template,
        })
    }

    /// Asks whether to put `asked` in place of `on_panel`, the template on
    /// the panel, in the application in use. It takes the place of the
    /// question there was. None if that application has no template.
    pub fn ask(&mut self, asked: &str, on_panel: &str) -> Option<Question> {
        let owner = self.owner()?;
        let question = Question {
            id: self.asked + 1,
            app: owner.label.clone(),
            uses: owner.template.clone(),
            on_panel: on_panel.to_string(),
            asked: asked.to_string(),
        };
        self.asked = question.id;
        self.question = Some(question.clone());
        Some(question)
    }

    /// What is being asked.
    pub fn question(&self) -> Option<&Question> {
        self.question.as_ref()
    }

    /// Takes the question away, with nothing changed. Whether there was one.
    pub fn drop_question(&mut self) -> bool {
        self.question.take().is_some()
    }

    /// Takes the question away if the template on the panel, `on_panel` now,
    /// is not the one it was asked about. Whether it did.
    pub fn drop_question_without(&mut self, on_panel: Option<&str>) -> bool {
        self.question
            .take_if(|question| Some(question.on_panel.as_str()) != on_panel)
            .is_some()
    }

    /// Answers the question `id`: with `change`, what it asked for is what
    /// this run of the application wants from now on. An answer to another
    /// question does nothing. Whether it was the one being asked.
    pub fn answer(&mut self, id: u64, change: bool) -> bool {
        let Some(question) = self.question.take_if(|question| question.id == id) else {
            return false;
        };
        if let Some(current) = self.current.clone().filter(|_| change) {
            self.kept.insert(current.run.pid, (current, question.asked));
        }
        true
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

        /// `front` comes at `ms` and rules half a second later.
        fn rules(&mut self, ms: u64, front: Front) {
            assert!(!self.at(ms, front.clone()), "{front:?}");
            assert!(self.at(ms + 500, front.clone()), "{front:?}");
        }

        /// Asks for `asked` over `on_panel`, and keeps it for this run.
        fn change_to(&mut self, asked: &str, on_panel: &str) {
            let question = self.follow.ask(asked, on_panel).expect("it asks");
            assert!(self.follow.answer(question.id, true), "{asked}");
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

    // --- A template picked by hand while an application has its own ---

    #[test]
    fn the_question_names_the_one_on_the_panel() {
        let mut looks = Looks::in_game();
        assert_eq!(looks.follow.question(), None);
        let first = looks.follow.ask("raid.yaml", "mist/").expect("it asks");
        assert_eq!(
            first,
            Question {
                id: first.id,
                app: "The game".into(),
                uses: "mist/".into(),
                on_panel: "mist/".into(),
                asked: "raid.yaml".into(),
            }
        );
        assert_eq!(looks.follow.question(), Some(&first));
        // Asking changes nothing by itself.
        assert_eq!(looks.follow.wanted(), Some("mist/"));

        // Once changed, the one on the panel is not the application's.
        assert!(looks.follow.answer(first.id, true));
        let second = looks.follow.ask("mist/", "raid.yaml").expect("it asks");
        assert_eq!(
            second,
            Question {
                id: second.id,
                app: "The game".into(),
                uses: "mist/".into(),
                on_panel: "raid.yaml".into(),
                asked: "mist/".into(),
            }
        );
        assert_ne!(second.id, first.id);
        assert_eq!(looks.follow.wanted(), Some("raid.yaml"));
        assert!(looks.follow.answer(second.id, true));
        assert_eq!(looks.follow.wanted(), Some("mist/"));
    }

    #[test]
    fn without_an_association_there_is_no_question() {
        // Nothing rules, an application without one, and the desktop.
        let mut looks = Looks::new();
        assert_eq!(looks.follow.ask("raid.yaml", "mine.yaml"), None);
        looks.rules(1000, app("browser.exe", 9));
        assert_eq!(looks.follow.ask("raid.yaml", "mine.yaml"), None);
        looks.rules(2000, Front::Desktop);
        assert_eq!(looks.follow.ask("raid.yaml", "mine.yaml"), None);
        assert_eq!(looks.follow.question(), None);
        assert!(!looks.follow.drop_question());
    }

    #[test]
    fn a_kept_choice_lasts_until_the_program_closes() {
        let mut looks = Looks::in_game();
        looks.change_to("raid.yaml", "mist/");
        assert_eq!(looks.follow.question(), None);
        assert_eq!(looks.follow.wanted(), Some("raid.yaml"));
        // The association is the one it was.
        let own = association("game.exe", "The game", "mist/");
        assert_eq!(looks.follow.owner(), Some(&own));
        assert_eq!(looks.follow.associations(), follow().associations());

        // Out and back, more than once: the same run keeps it.
        for (ms, front, wanted) in [
            (1000, app("browser.exe", 9), None),
            (2000, app("game.exe", 7), Some("raid.yaml")),
            (3000, Front::Desktop, None),
            (4000, app("game.exe", 7), Some("raid.yaml")),
            (5000, app("chat.exe", 8), Some("builtin:desktop/")),
            (6000, app("game.exe", 7), Some("raid.yaml")),
        ] {
            looks.rules(ms, front.clone());
            assert_eq!(looks.follow.wanted(), wanted, "{ms}: {front:?}");
        }

        // Closed and opened again, it has its own.
        looks.rules(7000, app("game.exe", 10));
        assert_eq!(looks.follow.wanted(), Some("mist/"));

        // So does a run that got the `pid` of the one that kept it.
        let again = Front::App(FrontApp {
            name: name("game.exe"),
            run: Run {
                pid: 7,
                started: 9999,
            },
        });
        looks.rules(8000, again);
        assert_eq!(looks.follow.wanted(), Some("mist/"));
    }

    #[test]
    fn each_app_keeps_its_own_choice() {
        let mut looks = Looks::in_game();
        looks.change_to("raid.yaml", "mist/");
        looks.rules(1000, app("chat.exe", 8));
        looks.change_to("wide.yaml", "builtin:desktop/");
        assert_eq!(looks.follow.wanted(), Some("wide.yaml"));
        looks.rules(2000, app("game.exe", 7));
        assert_eq!(looks.follow.wanted(), Some("raid.yaml"));

        // A second change in one of them takes the place of its first.
        looks.change_to("fog/", "raid.yaml");
        assert_eq!(looks.follow.wanted(), Some("fog/"));
        looks.rules(3000, app("chat.exe", 8));
        assert_eq!(looks.follow.wanted(), Some("wide.yaml"));
        looks.rules(4000, app("game.exe", 7));
        assert_eq!(looks.follow.wanted(), Some("fog/"));
    }

    #[test]
    fn an_old_answer_does_nothing() {
        let mut looks = Looks::in_game();
        let old = looks.follow.ask("raid.yaml", "mist/").unwrap();
        let new = looks.follow.ask("fog/", "mist/").unwrap();
        for change in [true, false] {
            assert!(!looks.follow.answer(old.id, change), "{change}");
            assert_eq!(looks.follow.question(), Some(&new), "{change}");
            assert_eq!(looks.follow.wanted(), Some("mist/"), "{change}");
        }

        // Kept, the question is over: a second answer comes too late.
        assert!(looks.follow.answer(new.id, false));
        assert_eq!(looks.follow.question(), None);
        assert_eq!(looks.follow.wanted(), Some("mist/"));
        assert!(!looks.follow.answer(new.id, true));
        assert_eq!(looks.follow.wanted(), Some("mist/"));

        // Nor does it answer one asked after there was none.
        let last = looks.follow.ask("raid.yaml", "mist/").unwrap();
        assert!(!looks.follow.answer(new.id, true));
        assert_eq!(looks.follow.question(), Some(&last));
        assert_eq!(looks.follow.wanted(), Some("mist/"));
    }

    #[test]
    fn a_question_goes_with_the_template_it_was_asked_about() {
        let mut looks = Looks::in_game();
        assert!(!looks.follow.drop_question_without(None));
        let question = looks.follow.ask("raid.yaml", "mist/").unwrap();
        assert!(!looks.follow.drop_question_without(Some("mist/")));
        assert_eq!(looks.follow.question(), Some(&question));
        assert!(looks.follow.drop_question_without(Some("mine.yaml")));
        assert_eq!(looks.follow.question(), None);

        // Nor does it stay when the panel has none with a name.
        looks.follow.ask("raid.yaml", "mist/").unwrap();
        assert!(looks.follow.drop_question_without(None));
        assert_eq!(looks.follow.question(), None);
    }

    #[test]
    fn a_dropped_question_is_not_answered() {
        let mut looks = Looks::in_game();
        assert!(!looks.follow.drop_question());
        let question = looks.follow.ask("raid.yaml", "mist/").unwrap();
        assert!(looks.follow.drop_question());
        assert_eq!(looks.follow.question(), None);
        assert!(!looks.follow.drop_question());
        assert!(!looks.follow.answer(question.id, true));
        assert_eq!(looks.follow.wanted(), Some("mist/"));
    }

    #[test]
    fn leaving_drops_the_question() {
        // Another with its own, one without, the desktop, and another run of
        // the same one.
        for front in [
            app("chat.exe", 8),
            app("browser.exe", 9),
            Front::Desktop,
            app("game.exe", 10),
        ] {
            let mut looks = Looks::in_game();
            let question = looks.follow.ask("raid.yaml", "mist/").unwrap();
            // The tray that asked, and a glance, leave it there.
            assert!(!looks.at(1000, Front::Passing), "{front:?}");
            assert!(!looks.at(2000, Front::Passing), "{front:?}");
            assert!(!looks.at(3000, front.clone()), "{front:?}");
            assert!(!looks.at(3499, front.clone()), "{front:?}");
            assert_eq!(looks.follow.question(), Some(&question), "{front:?}");

            assert!(looks.at(3500, front.clone()), "{front:?}");
            assert_eq!(looks.follow.question(), None, "{front:?}");
            // Its answer comes late, and back in the game nothing is kept.
            assert!(!looks.follow.answer(question.id, true), "{front:?}");
            looks.rules(4000, app("game.exe", 7));
            assert_eq!(looks.follow.question(), None, "{front:?}");
            assert_eq!(looks.follow.wanted(), Some("mist/"), "{front:?}");
        }

        // Closed behind the taskbar, too.
        let mut looks = Looks::in_game();
        looks.follow.ask("raid.yaml", "mist/").unwrap();
        assert!(!looks.at_closed(1000, Front::Passing));
        assert!(looks.at_closed(1500, Front::Passing));
        assert_eq!(looks.follow.question(), None);
    }

    #[test]
    fn the_last_pick_is_the_one_asked() {
        let mut looks = Looks::in_game();
        let first = looks.follow.ask("raid.yaml", "mist/").unwrap();
        let last = looks.follow.ask("fog/", "mist/").unwrap();
        assert_ne!(last.id, first.id);
        assert_eq!(last.asked, "fog/");
        assert_eq!(looks.follow.question(), Some(&last));
        assert!(looks.follow.answer(last.id, true));
        assert_eq!(looks.follow.question(), None);
        assert_eq!(looks.follow.wanted(), Some("fog/"));
    }

    #[test]
    fn a_new_association_forgets_the_kept_choice() {
        let game = |template| association("game.exe", "The game", template);
        let chat = |template| association("chat.exe", "The chat", template);
        // Both have one kept, and the game rules.
        let kept = || {
            let mut looks = Looks::in_game();
            looks.rules(1000, app("chat.exe", 8));
            looks.change_to("wide.yaml", "builtin:desktop/");
            looks.rules(2000, app("game.exe", 7));
            looks.change_to("raid.yaml", "mist/");
            looks
        };

        // Another template for the game: only what the game kept is gone.
        let mut looks = kept();
        looks
            .follow
            .set_associations(vec![game("fog/"), chat("builtin:desktop/")]);
        assert_eq!(looks.follow.wanted(), Some("fog/"));
        looks.rules(3000, app("chat.exe", 8));
        assert_eq!(looks.follow.wanted(), Some("wide.yaml"));

        // Taken away, and given again as it was: it starts from its own.
        let mut looks = kept();
        looks
            .follow
            .set_associations(vec![chat("builtin:desktop/")]);
        assert_eq!(looks.follow.wanted(), None);
        looks
            .follow
            .set_associations(vec![game("mist/"), chat("builtin:desktop/")]);
        assert_eq!(looks.follow.wanted(), Some("mist/"));

        // Read again as they are, or with a change for the other one and one
        // more in the list, the game keeps it.
        let mut looks = kept();
        looks
            .follow
            .set_associations(follow().associations().to_vec());
        assert_eq!(looks.follow.wanted(), Some("raid.yaml"));
        looks.follow.set_associations(vec![
            association("other.exe", "The other", "fog/"),
            chat("fog/"),
            game("mist/"),
        ]);
        assert_eq!(looks.follow.wanted(), Some("raid.yaml"));
        looks.rules(3000, app("chat.exe", 8));
        assert_eq!(looks.follow.wanted(), Some("fog/"));
    }

    #[test]
    fn a_new_association_drops_the_question_of_its_app() {
        let chat = association("chat.exe", "The chat", "builtin:desktop/");
        let fog = association("game.exe", "The game", "fog/");
        for associations in [vec![fog, chat.clone()], vec![chat]] {
            let mut looks = Looks::in_game();
            let question = looks.follow.ask("raid.yaml", "mist/").unwrap();
            let wanted = associations
                .iter()
                .find(|a| a.app == name("game.exe"))
                .map(|a| a.template.clone());
            looks.follow.set_associations(associations);
            assert_eq!(looks.follow.question(), None, "{wanted:?}");
            assert!(!looks.follow.answer(question.id, true), "{wanted:?}");
            assert_eq!(looks.follow.wanted(), wanted.as_deref());
        }

        // One for another application leaves it waiting.
        let mut looks = Looks::in_game();
        let question = looks.follow.ask("raid.yaml", "mist/").unwrap();
        looks
            .follow
            .set_associations(vec![association("game.exe", "The game", "mist/")]);
        assert_eq!(looks.follow.question(), Some(&question));
        assert!(looks.follow.answer(question.id, true));
        assert_eq!(looks.follow.wanted(), Some("raid.yaml"));
    }

    // --- A template that has another name now ---

    #[test]
    fn every_association_with_the_template_takes_its_new_name() {
        let mut follow = AppFollow::new(vec![
            association("game.exe", "The game", "builtin:mist/"),
            association("chat.exe", "The chat", "mist/"),
            association("other.exe", "The other", "builtin:mist/"),
            association("last.exe", "The last", "builtin:mist.yaml"),
        ]);

        follow.rename_template("builtin:mist/", "mist 2/");

        // In their order, with their labels, and only those that had that one.
        assert_eq!(
            follow.associations(),
            [
                association("game.exe", "The game", "mist 2/"),
                association("chat.exe", "The chat", "mist/"),
                association("other.exe", "The other", "mist 2/"),
                association("last.exe", "The last", "builtin:mist.yaml"),
            ]
        );
    }

    #[test]
    fn the_application_in_use_wants_the_new_name_at_once() {
        let mut looks = Looks::in_game();
        looks.follow.rename_template("mist/", "fog/");
        assert_eq!(looks.follow.wanted(), Some("fog/"));
        assert_eq!(looks.follow.last_run(), Some(&run(7)));
        // It is the same application, so nothing else changed.
        assert!(!looks.at(1000, app("game.exe", 7)));
        assert!(!looks.at(1500, app("game.exe", 7)));

        // One that nobody has changes nothing.
        let before = looks.follow.associations().to_vec();
        looks.follow.rename_template("mist/", "rain/");
        assert_eq!(looks.follow.associations(), before);
        assert_eq!(looks.follow.wanted(), Some("fog/"));
    }

    #[test]
    fn a_kept_choice_takes_the_new_name() {
        // The game keeps by hand the one the chat has, and the chat another.
        let mut looks = Looks::in_game();
        looks.change_to("builtin:desktop/", "mist/");
        looks.rules(1000, app("chat.exe", 8));
        looks.change_to("wide.yaml", "builtin:desktop/");

        looks.follow.rename_template("builtin:desktop/", "desktop/");

        // Its own is another one now, and what was kept by hand is still kept.
        assert_eq!(
            looks.follow.owner(),
            Some(&association("chat.exe", "The chat", "desktop/"))
        );
        assert_eq!(looks.follow.wanted(), Some("wide.yaml"));
        // Kept in an application that was not in use.
        looks.rules(2000, app("game.exe", 7));
        assert_eq!(looks.follow.wanted(), Some("desktop/"));
        assert_eq!(
            looks.follow.owner(),
            Some(&association("game.exe", "The game", "mist/"))
        );

        // For as long as that run lasts, as any other.
        looks.rules(3000, app("game.exe", 9));
        assert_eq!(looks.follow.wanted(), Some("mist/"));
    }

    #[test]
    fn the_open_question_takes_the_new_name() {
        // The one the application has, which is the one on the panel.
        let mut looks = Looks::in_game();
        let asked = looks.follow.ask("raid.yaml", "mist/").unwrap();
        looks.follow.rename_template("mist/", "fog/");
        assert_eq!(
            looks.follow.question(),
            Some(&Question {
                id: asked.id,
                app: "The game".into(),
                uses: "fog/".into(),
                on_panel: "fog/".into(),
                asked: "raid.yaml".into(),
            })
        );
        assert!(!looks.follow.drop_question_without(Some("fog/")));
        assert!(looks.follow.answer(asked.id, true));
        assert_eq!(looks.follow.wanted(), Some("raid.yaml"));

        // The one it asks for: the answer puts the new one.
        let mut looks = Looks::in_game();
        let asked = looks.follow.ask("raid.yaml", "mist/").unwrap();
        looks.follow.rename_template("raid.yaml", "raid 2/");
        let question = looks.follow.question().unwrap();
        assert_eq!(
            (question.uses.as_str(), question.asked.as_str()),
            ("mist/", "raid 2/")
        );
        assert!(looks.follow.answer(asked.id, true));
        assert_eq!(looks.follow.wanted(), Some("raid 2/"));
    }

    // --- A template that is no more ---

    #[test]
    fn what_was_kept_by_hand_is_forgotten() {
        // The game keeps `raid.yaml` by hand, and so does another run of it; the
        // chat keeps another one.
        let mut looks = Looks::in_game();
        looks.change_to("raid.yaml", "mist/");
        looks.rules(1000, app("game.exe", 9));
        looks.change_to("raid.yaml", "mist/");
        looks.rules(2000, app("chat.exe", 8));
        looks.change_to("wide.yaml", "builtin:desktop/");
        let associations = looks.follow.associations().to_vec();

        // One nobody has changes nothing, and neither does a name like it.
        for other in ["fog/", "raid/", "builtin:raid.yaml", ""] {
            looks.follow.forget_template(other);
        }
        looks.rules(3000, app("game.exe", 7));
        assert_eq!(looks.follow.wanted(), Some("raid.yaml"));

        looks.follow.forget_template("raid.yaml");

        // Its own comes back at once, and in the run that was not in use too.
        assert_eq!(looks.follow.wanted(), Some("mist/"));
        assert_eq!(looks.follow.last_run(), Some(&run(7)));
        looks.rules(4000, app("game.exe", 9));
        assert_eq!(looks.follow.wanted(), Some("mist/"));
        looks.rules(5000, app("chat.exe", 8));
        assert_eq!(looks.follow.wanted(), Some("wide.yaml"));
        // Which one each application has is not said here.
        assert_eq!(looks.follow.associations(), associations);
    }

    #[test]
    fn a_question_that_names_it_goes() {
        // The one the application has, the one on the panel and the one asked for.
        for named in ["mist/", "fog/", "raid.yaml"] {
            let mut looks = Looks::in_game();
            looks.change_to("fog/", "mist/");
            let question = looks.follow.ask("raid.yaml", "fog/").unwrap();
            assert_eq!(
                (question.uses.as_str(), question.on_panel.as_str()),
                ("mist/", "fog/")
            );

            for other in ["wide.yaml", "raid/", "builtin:mist/"] {
                looks.follow.forget_template(other);
                assert_eq!(looks.follow.question(), Some(&question), "{other}");
            }
            looks.follow.forget_template(named);

            assert_eq!(looks.follow.question(), None, "{named}");
            assert!(!looks.follow.answer(question.id, true), "{named}");
            assert_ne!(looks.follow.wanted(), Some("raid.yaml"), "{named}");
        }
    }
}
