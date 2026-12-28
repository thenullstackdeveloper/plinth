//! The panel follows the application in front: its template comes up while
//! it is in use, and the one the user chose comes back when it is not. What
//! is saved never changes for this.

use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use plinth_application::{
    AppFollow, ApplicationsStore, Clock, ConfigStore, Front, FrontAppReader, GameKeybindProvider,
    InputSender,
};
use tauri::{AppHandle, Emitter, Manager, Runtime};

use crate::commands::{AppPanel, PANEL_CHANGED_EVENT, SETTINGS_CHANGED_EVENT};
use crate::displays::{in_turn, on_displays_changed};
use crate::panel::Panel;
use crate::templates::{
    app_template, check_with_wow_catalog, pick_startup_template, TemplateFolders,
};
use crate::tray::check_active_template;

/// How often what is in front is looked at.
const LOOK_EVERY: Duration = Duration::from_millis(100);

/// What reads the application in front on the running platform. Only Windows
/// is read; elsewhere the panel follows none.
#[cfg(target_os = "windows")]
fn platform_front_app() -> impl FrontAppReader {
    plinth_infra::front_app::WindowsFrontApp::new()
}

#[cfg(not(target_os = "windows"))]
fn platform_front_app() -> impl FrontAppReader {
    plinth_infra::front_app::NoFrontApp
}

/// The associations `store` has. A file that is not valid counts as none,
/// and the log says why.
pub fn associations_of(store: &dyn ApplicationsStore) -> Vec<plinth_application::Association> {
    store.load().unwrap_or_else(|e| {
        eprintln!("plinth: {}; no application has a template", e.0);
        Vec::new()
    })
}

/// One look at what is in front: whether the application in use changed.
/// Whether the last one is still open is only asked when something passes in
/// front of it, which is when it counts.
pub fn look_once(reader: &mut dyn FrontAppReader, follow: &Mutex<AppFollow>, now: Instant) -> bool {
    let front = reader.front();
    let mut follow = follow.lock().unwrap_or_else(PoisonError::into_inner);
    let running =
        front == Front::Passing && follow.last_run().is_some_and(|run| reader.is_running(run));
    follow.see(front, running, now)
}

/// Puts on `panel` the template the application in use wants, or, once none
/// is wanted, the one the user chose. One that does not load or fit leaves
/// the user's. A locked panel keeps what it has. Returns whether the template
/// on screen changed; nothing is saved, and nothing is read from the disk
/// while no application has to do with the panel.
pub fn settle_panel<I, P, C, S>(
    folders: &TemplateFolders,
    wanted: Option<&str>,
    panel: &mut Panel<I, P, C, S>,
) -> bool
where
    I: InputSender,
    P: GameKeybindProvider,
    C: Clock,
    S: ConfigStore,
{
    if panel.is_locked() || (wanted.is_some() && wanted == panel.template_name()) {
        return false;
    }
    let size = panel.size();
    let of_app = app_template(folders, wanted, size);
    let for_app = of_app.is_some();
    let template = match of_app {
        Some(template) => template,
        None if !panel.is_for_app() => return false,
        None => pick_startup_template(folders, panel.last_template(), |package| {
            check_with_wow_catalog(package, size)
        }),
    };
    let changes = template.name.as_deref() != panel.template_name();
    if let Err(e) = panel.show_for_display(size, template.name.as_deref(), &template.package) {
        eprintln!("plinth: could not follow the application in front: {e}");
        return false;
    }
    panel.set_for_app(for_app);
    changes
}

/// The key of the template the application in use wants.
pub(crate) fn wanted_now<R: Runtime>(app: &AppHandle<R>) -> Option<String> {
    app.state::<Mutex<AppFollow>>()
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .wanted()
        .map(str::to_string)
}

/// The name of the application whose template is the one on the panel,
/// `on_panel`, because that application is in use.
pub(crate) fn app_on_panel(follow: &AppFollow, on_panel: Option<&str>) -> Option<String> {
    follow
        .owner()
        .filter(|owner| on_panel == Some(owner.template.as_str()))
        .map(|owner| owner.label.clone())
}

/// [`settle_panel`] on the panel of `app`, in turn with the changes of the
/// displays, and tells the tray, the panel and Plinth settings. Never on the
/// main thread, which must not wait for its turn.
pub(crate) fn settle<R: Runtime>(app: &AppHandle<R>) {
    in_turn(|| {
        let wanted = wanted_now(app);
        let changed = {
            let state = app.state::<Mutex<AppPanel>>();
            let mut panel = state.lock().unwrap_or_else(PoisonError::into_inner);
            let folders = app.state::<TemplateFolders>();
            let changed = settle_panel(&folders, wanted.as_deref(), &mut panel);
            if changed {
                check_active_template(app, panel.template_name());
            }
            changed
        };
        let events = [
            (PANEL_CHANGED_EVENT, changed),
            (SETTINGS_CHANGED_EVENT, true),
        ];
        for (event, _) in events.into_iter().filter(|(_, told)| *told) {
            if let Err(e) = app.emit(event, ()) {
                eprintln!("plinth: could not tell the application in use changed: {e}");
            }
        }
    });
}

/// [`settle`] on a thread of its own, for who cannot wait.
pub(crate) fn settle_apart<R: Runtime>(app: &AppHandle<R>) {
    let app = app.clone();
    std::thread::spawn(move || settle(&app));
}

/// The lock of the panel changed: unlocked, it takes what it kept waiting,
/// the template for the displays connected now or the one of the application
/// in use. On a thread of its own, once the press has its answer.
pub(crate) fn catch_up_apart<R: Runtime>(app: &AppHandle<R>) {
    let app = app.clone();
    std::thread::spawn(move || {
        let held_back = {
            let state = app.state::<Mutex<AppPanel>>();
            let panel = state.lock().unwrap_or_else(PoisonError::into_inner);
            !panel.is_locked() && panel.is_held_back()
        };
        if held_back {
            on_displays_changed(&app);
        } else {
            settle(&app);
        }
    });
}

/// Reads the associations again, then [`settle`]s, on a thread of its own: a
/// template that has been mended comes up without leaving its application.
pub(crate) fn reload_apart<R: Runtime>(app: &AppHandle<R>) {
    let app = app.clone();
    std::thread::spawn(move || {
        let associations = associations_of(app.state::<Arc<dyn ApplicationsStore>>().as_ref());
        app.state::<Mutex<AppFollow>>()
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .set_associations(associations);
        settle(&app);
    });
}

/// Starts the thread that looks at what is in front for as long as Plinth
/// runs.
pub(crate) fn start_following<R: Runtime>(app: &AppHandle<R>) -> std::io::Result<()> {
    let app = app.clone();
    std::thread::Builder::new()
        .name("plinth-front-app".into())
        .spawn(move || {
            let mut reader = platform_front_app();
            loop {
                if look_once(
                    &mut reader,
                    &app.state::<Mutex<AppFollow>>(),
                    Instant::now(),
                ) {
                    settle(&app);
                }
                std::thread::sleep(LOOK_EVERY);
            }
        })?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::panel::PANEL_SIZE;
    use crate::templates::{columns_template, follow_with_app};
    use crate::window::MonitorInfo;
    use plinth_application::ports::{DisplayPrefs, KeySize, Layout, Motion};
    use plinth_application::testing::{
        FakeClock, FakeFrontApp, FakeInputSender, InMemoryConfigStore, RecordingBackground,
    };
    use plinth_application::{
        AppName, Association, Background, Front, FrontApp, KeyEvent, Prefs, Run,
    };
    use plinth_domain::{ComponentId, Gesture, PanelSize, ScanCode, SidebarSide};
    use plinth_infra::keybinds_static::StaticKeybindProvider;
    use plinth_infra::template_dir::TemplateDir;
    use std::path::PathBuf;
    use std::sync::Arc;
    use std::time::Duration;

    /// `run` holds shift+W and `farm` loops F every second; the lock is in
    /// the sidebar. A second page tells whether the panel started over.
    const KEEPS_RUNNING: &str = r#"schema_version: "1.0"
metadata: { game: "World of Warcraft", version: "1.0", author: "plinth" }
pages:
  - id: main
    components:
      - { id: run, position: { row: 0, col: 0 }, hold: "shift+w", label: "Run" }
      - { id: farm, position: { row: 0, col: 1 }, loop: { keys: "f", every_ms: 1000 }, label: "Farm" }
  - id: more
    components:
      - { id: map, position: { row: 0, col: 0 }, keys: "m", label: "Map" }
sidebar:
  default_side: right
  components:
    - { id: lock, position: { row: 0, col: 0 }, action: "app.toggle_lock", label: "Lock" }
"#;

    const SHIFT: ScanCode = ScanCode(42);
    const W: ScanCode = ScanCode(17);

    type TestPanel = Panel<FakeInputSender, StaticKeybindProvider, FakeClock, InMemoryConfigStore>;

    /// A program in front: the run is the same for one name.
    fn app(program: &str) -> Front {
        Front::App(FrontApp {
            name: AppName::new(program).unwrap(),
            run: Run {
                pid: program.len() as u32,
                started: 7,
            },
        })
    }

    fn association(program: &str, template: &str) -> Association {
        Association {
            app: AppName::new(program).unwrap(),
            label: program.into(),
            template: template.into(),
        }
    }

    /// Plinth with nothing but its panel: the user chose `mine.yaml`, which
    /// is on it, and what is in front is what the test says.
    struct Desk {
        root: PathBuf,
        folders: TemplateFolders,
        panel: TestPanel,
        background: Arc<RecordingBackground>,
        follow: Mutex<AppFollow>,
        reader: FakeFrontApp,
        now: Instant,
    }

    impl Drop for Desk {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.root);
        }
    }

    impl Desk {
        /// In the user's folder, `mine.yaml`, `mist.yaml` and `chat.yaml`,
        /// which all keep things running; in the built-in one, `desktop/`.
        fn new(test: &str, associations: &[(&str, &str)]) -> Self {
            let root = std::env::temp_dir().join(format!(
                "plinth-applications-panel-{}-{test}",
                std::process::id()
            ));
            let _ = std::fs::remove_dir_all(&root);
            std::fs::create_dir_all(root.join("builtin/desktop")).unwrap();
            std::fs::create_dir_all(root.join("user")).unwrap();
            std::fs::write(
                root.join("builtin/desktop/template.yaml"),
                columns_template(3),
            )
            .unwrap();
            for name in ["mine.yaml", "mist.yaml", "chat.yaml"] {
                std::fs::write(root.join("user").join(name), KEEPS_RUNNING).unwrap();
            }
            let folders = TemplateFolders {
                builtin: TemplateDir::new(root.join("builtin")),
                user: TemplateDir::new(root.join("user")),
            };
            let (panel, background) = Self::panel(&folders, "mine.yaml", "mine.yaml", PANEL_SIZE);
            Self {
                root,
                folders,
                panel,
                background,
                follow: Mutex::new(AppFollow::new(
                    associations
                        .iter()
                        .map(|(program, template)| association(program, template))
                        .collect(),
                )),
                reader: FakeFrontApp {
                    front: Front::Desktop,
                    running: true,
                },
                now: Instant::now(),
            }
        }

        /// A panel of `size` that shows `shown`, with `last` the one the user
        /// chose, and the background its loops go to.
        fn panel(
            folders: &TemplateFolders,
            shown: &str,
            last: &str,
            size: PanelSize,
        ) -> (TestPanel, Arc<RecordingBackground>) {
            let mut panel = Panel::new(
                &folders.read(shown).unwrap(),
                StaticKeybindProvider::wow_defaults(),
                FakeInputSender::new(),
                FakeClock::new(),
                InMemoryConfigStore::new(Prefs {
                    sidebar_side: SidebarSide::Right,
                    last_template: Some(last.into()),
                    display: DisplayPrefs::default(),
                    key_size: KeySize::Small,
                    layout: Layout::default(),
                    motion: Motion::default(),
                    keep_mouse_off: true,
                }),
                size,
            )
            .expect("the template loads")
            .named(Some(shown.into()));
            let background = Arc::new(RecordingBackground::new());
            panel.set_background(Arc::clone(&background) as Arc<dyn Background>);
            (panel, background)
        }

        /// Writes the user's template `name`.
        fn write(&self, name: &str, yaml: &str) {
            std::fs::write(self.root.join("user").join(name), yaml).unwrap();
        }

        /// `front` stays in front for half a second, looked at when it comes
        /// and when that is over: whether what rules changed.
        fn see(&mut self, front: Front) -> bool {
            self.reader.front = front;
            self.now += Duration::from_secs(1);
            let first = look_once(&mut self.reader, &self.follow, self.now);
            assert!(!first, "nothing rules at first sight");
            self.now += Duration::from_millis(500);
            look_once(&mut self.reader, &self.follow, self.now)
        }

        /// Puts the panel up to date, as after a change of what rules.
        fn settle(&mut self) -> bool {
            let wanted = self.follow.lock().unwrap().wanted().map(str::to_string);
            settle_panel(&self.folders, wanted.as_deref(), &mut self.panel)
        }

        /// `front` comes to the front and rules: whether the panel changed.
        fn go_to(&mut self, front: Front) -> bool {
            assert!(self.see(front.clone()), "{front:?} rules");
            self.settle()
        }

        fn tap(&mut self, id: &str) {
            let seen = self.panel.render().view.key;
            self.panel.press(id, &seen, false, Gesture::Tap).unwrap();
        }

        /// Holds the keys of `run` and starts the loop of `farm`.
        fn keep_running(&mut self) {
            self.tap("run");
            self.tap("farm");
        }

        fn shown(&self) -> Option<&str> {
            self.panel.template_name()
        }

        fn sent(&self) -> Vec<KeyEvent> {
            self.panel.input().recorded()
        }

        /// What the user chose is still what it was, and nothing was saved.
        fn assert_chosen_kept(&self) {
            assert_eq!(self.panel.last_template(), Some("mine.yaml"));
            assert_eq!(self.panel.config().saves(), 0);
            let saved = self.panel.config().load().unwrap();
            assert_eq!(saved.last_template.as_deref(), Some("mine.yaml"));
        }
    }

    /// What `run` sends when it is pressed, and nothing more.
    fn held() -> Vec<KeyEvent> {
        vec![KeyEvent::down(SHIFT), KeyEvent::down(W)]
    }

    fn farm() -> Vec<ComponentId> {
        vec![ComponentId::new("farm")]
    }

    #[test]
    fn the_app_puts_its_template_and_leaving_brings_back_the_chosen_one() {
        let mut desk = Desk::new(
            "puts",
            &[("game.exe", "mist.yaml"), ("chat.exe", "chat.yaml")],
        );
        // The game is the first application seen: it was there before Plinth.
        assert!(desk.go_to(app("game.exe")));
        assert_eq!(desk.shown(), Some("mist.yaml"));
        desk.assert_chosen_kept();
        // Once it is there, there is nothing left to put.
        assert!(!desk.settle());

        // To an application without one, to the desktop, and to another with
        // its own.
        assert!(desk.go_to(app("browser.exe")));
        assert_eq!(desk.shown(), Some("mine.yaml"));
        assert!(desk.go_to(app("game.exe")));
        assert_eq!(desk.shown(), Some("mist.yaml"));
        assert!(desk.go_to(Front::Desktop));
        assert_eq!(desk.shown(), Some("mine.yaml"));
        assert!(desk.go_to(app("game.exe")));
        assert!(desk.go_to(app("chat.exe")));
        assert_eq!(desk.shown(), Some("chat.yaml"));
        desk.assert_chosen_kept();
        assert_eq!(desk.panel.size(), PANEL_SIZE);
    }

    #[test]
    fn a_closed_game_behind_the_taskbar_brings_back_the_chosen_one() {
        let mut desk = Desk::new("closed", &[("game.exe", "mist.yaml")]);
        assert!(desk.go_to(app("game.exe")));
        // The taskbar, with the game still open.
        assert!(!desk.see(Front::Passing));
        assert!(!desk.settle());
        assert_eq!(desk.shown(), Some("mist.yaml"));

        desk.reader.running = false;
        assert!(desk.go_to(Front::Passing));
        assert_eq!(desk.shown(), Some("mine.yaml"));
        desk.assert_chosen_kept();
    }

    #[test]
    fn a_look_asks_about_the_last_app_that_ruled() {
        /// What is in front, and the runs it was asked about.
        struct Asked(Front, Mutex<Vec<Run>>);

        impl FrontAppReader for Asked {
            fn front(&mut self) -> Front {
                self.0.clone()
            }

            fn is_running(&self, run: &Run) -> bool {
                self.1.lock().unwrap().push(*run);
                true
            }
        }

        let follow = Mutex::new(AppFollow::new(Vec::new()));
        let mut reader = Asked(app("browser.exe"), Mutex::new(Vec::new()));
        let start = Instant::now();
        assert!(!look_once(&mut reader, &follow, start));
        assert!(look_once(
            &mut reader,
            &follow,
            start + Duration::from_millis(500)
        ));
        // No other run was there to ask about.
        let run = Run {
            pid: "browser.exe".len() as u32,
            started: 7,
        };
        reader.0 = Front::Passing;
        assert!(!look_once(
            &mut reader,
            &follow,
            start + Duration::from_secs(1)
        ));
        let asked = reader.1.into_inner().unwrap();
        assert!(!asked.is_empty());
        assert!(asked.iter().all(|asked| *asked == run), "{asked:?}");
    }

    #[test]
    fn a_change_lets_go_of_the_keys_and_stops_the_loops() {
        let mut desk = Desk::new("lets-go", &[("game.exe", "mist.yaml")]);
        desk.keep_running();
        assert_eq!(desk.sent(), held());
        assert_eq!(desk.background.started().len(), 1);
        assert_eq!(desk.background.stopped(), vec![]);

        // Into the game: only releases, the key before its modifier.
        assert!(desk.go_to(app("game.exe")));
        assert_eq!(desk.sent()[2..], [KeyEvent::up(W), KeyEvent::up(SHIFT)]);
        assert_eq!(desk.background.stopped(), farm());

        // Out of it, the same with what the game kept running.
        desk.keep_running();
        assert_eq!(desk.sent()[4..], held());
        assert_eq!(desk.background.started().len(), 2);
        assert!(desk.go_to(Front::Desktop));
        assert_eq!(desk.sent()[6..], [KeyEvent::up(W), KeyEvent::up(SHIFT)]);
        assert_eq!(desk.background.stopped(), [farm(), farm()].concat());

        // Back in the game nothing goes on by itself.
        assert!(desk.go_to(app("game.exe")));
        assert_eq!(desk.sent().len(), 8);
        assert_eq!(desk.background.started().len(), 2);
        assert!(!desk.panel.watches_held_keys());
    }

    #[test]
    fn a_template_that_does_not_fit_leaves_the_chosen_one() {
        let mut desk = Desk::new(
            "does-not-fit",
            &[
                ("game.exe", "mist.yaml"),
                ("wide.exe", "eleven.yaml"),
                ("broken.exe", "broken.yaml"),
                ("gone.exe", "gone.yaml"),
            ],
        );
        // Eleven columns need 800px, and the page has 772px.
        desk.write("eleven.yaml", &columns_template(11));
        desk.write("broken.yaml", "pages: nope\n");
        desk.keep_running();
        let generation = desk.panel.render().generation;
        for program in ["wide.exe", "broken.exe", "gone.exe"] {
            assert!(!desk.go_to(app(program)), "{program}");
            assert_eq!(desk.shown(), Some("mine.yaml"), "{program}");
        }
        // The panel did not even start over.
        assert_eq!(desk.panel.render().generation, generation);
        assert_eq!(desk.sent(), held());
        assert_eq!(desk.background.stopped(), vec![]);

        // Coming from the game, it is the chosen one that comes back.
        for program in ["wide.exe", "broken.exe", "gone.exe"] {
            assert!(desk.go_to(app("game.exe")), "{program}");
            assert!(desk.go_to(app(program)), "{program}");
            assert_eq!(desk.shown(), Some("mine.yaml"), "{program}");
        }
        desk.assert_chosen_kept();
        assert!(desk.panel.take_startup_errors().is_empty());
    }

    #[test]
    fn without_associations_nothing_changes() {
        let mut desk = Desk::new("without", &[]);
        desk.keep_running();
        let generation = desk.panel.render().generation;
        for front in [app("game.exe"), app("browser.exe"), Front::Desktop] {
            assert!(!desk.go_to(front.clone()), "{front:?}");
        }
        assert_eq!(desk.shown(), Some("mine.yaml"));
        assert_eq!(desk.panel.render().generation, generation);
        assert_eq!(desk.sent(), held());
        assert_eq!(desk.background.stopped(), vec![]);
        desk.assert_chosen_kept();

        // Nor with the chosen one waiting for a larger display, and the
        // default one on the panel meanwhile.
        desk.write("mine.yaml", &columns_template(11));
        let (panel, _) = Desk::panel(&desk.folders, "builtin:desktop/", "mine.yaml", PANEL_SIZE);
        desk.panel = panel;
        let generation = desk.panel.render().generation;
        assert!(!desk.go_to(app("game.exe")));
        assert_eq!(desk.shown(), Some("builtin:desktop/"));
        assert_eq!(desk.panel.render().generation, generation);
        desk.assert_chosen_kept();
    }

    #[test]
    fn the_same_template_stops_nothing() {
        let mut desk = Desk::new(
            "same",
            &[
                ("game.exe", "mist.yaml"),
                ("launcher.exe", "mist.yaml"),
                ("editor.exe", "mine.yaml"),
            ],
        );
        // An application with the template the user chose.
        desk.keep_running();
        assert!(!desk.go_to(app("editor.exe")));
        assert!(!desk.go_to(Front::Desktop));
        assert_eq!(desk.sent(), held());
        assert_eq!(desk.background.stopped(), vec![]);

        // Two applications with the same one.
        assert!(desk.go_to(app("launcher.exe")));
        desk.keep_running();
        let (sent, stopped) = (desk.sent(), desk.background.stopped());
        let generation = desk.panel.render().generation;
        assert!(!desk.go_to(app("game.exe")));
        assert!(!desk.go_to(app("launcher.exe")));
        assert_eq!(desk.shown(), Some("mist.yaml"));
        assert_eq!(desk.panel.render().generation, generation);
        assert_eq!(desk.sent(), sent);
        assert_eq!(desk.background.stopped(), stopped);
        assert!(desk.panel.watches_held_keys());
    }

    #[test]
    fn a_locked_panel_keeps_its_template() {
        let mut desk = Desk::new(
            "locked",
            &[("game.exe", "mist.yaml"), ("chat.exe", "chat.yaml")],
        );
        assert!(desk.go_to(app("game.exe")));
        desk.tap("lock");
        assert!(desk.panel.is_locked());
        // The lock stops what was running, not what is started after it.
        desk.keep_running();
        let (sent, stopped) = (desk.sent(), desk.background.stopped());
        let generation = desk.panel.render().generation;

        for front in [
            app("browser.exe"),
            app("chat.exe"),
            Front::Desktop,
            app("game.exe"),
        ] {
            assert!(!desk.go_to(front.clone()), "{front:?}");
            assert_eq!(desk.shown(), Some("mist.yaml"), "{front:?}");
        }
        assert!(desk.panel.is_locked());
        assert_eq!(desk.panel.render().generation, generation);
        assert_eq!(desk.sent(), sent);
        assert_eq!(desk.background.stopped(), stopped);
        assert!(desk.panel.watches_held_keys());

        // The user's own stays too when the game comes.
        let mut desk = Desk::new("locked-mine", &[("game.exe", "mist.yaml")]);
        desk.tap("lock");
        assert!(!desk.go_to(app("game.exe")));
        assert_eq!(desk.shown(), Some("mine.yaml"));
        assert!(desk.panel.is_locked());
    }

    #[test]
    fn unlocking_catches_up() {
        for (test, front, expected) in [
            ("unlock-chat", app("chat.exe"), "chat.yaml"),
            ("unlock-browser", app("browser.exe"), "mine.yaml"),
            ("unlock-desktop", Front::Desktop, "mine.yaml"),
        ] {
            let mut desk = Desk::new(
                test,
                &[("game.exe", "mist.yaml"), ("chat.exe", "chat.yaml")],
            );
            assert!(desk.go_to(app("game.exe")), "{test}");
            desk.tap("lock");
            assert!(!desk.go_to(front), "{test}");
            desk.keep_running();
            assert_eq!(desk.background.stopped(), vec![], "{test}");

            desk.tap("lock");
            assert!(!desk.panel.is_locked(), "{test}");
            assert_eq!(desk.shown(), Some("mist.yaml"), "{test}");
            assert!(desk.settle(), "{test}");
            assert_eq!(desk.shown(), Some(expected), "{test}");
            assert!(!desk.panel.is_locked(), "{test}");
            // What was running goes with the template it was on.
            assert_eq!(
                desk.sent(),
                [held(), vec![KeyEvent::up(W), KeyEvent::up(SHIFT)]].concat(),
                "{test}"
            );
            assert_eq!(desk.background.stopped(), farm(), "{test}");
            desk.assert_chosen_kept();
        }

        // Unlocked where it was locked, there is nothing to catch up with.
        let mut desk = Desk::new("unlock-same", &[("game.exe", "mist.yaml")]);
        assert!(desk.go_to(app("game.exe")));
        desk.tap("lock");
        desk.tap("lock");
        assert!(!desk.settle());
        assert_eq!(desk.shown(), Some("mist.yaml"));
    }

    fn monitor(id: &str, x: i32, width: u32, height: u32, primary: bool) -> MonitorInfo {
        MonitorInfo {
            id: Some(id.to_string()),
            x,
            y: 0,
            width,
            height,
            scale: 1.0,
            primary,
        }
    }

    #[test]
    fn a_locked_panel_without_its_display_shows_one_that_fits() {
        const DISPLAY2: &str = r"\\.\DISPLAY2";
        let saved = DisplayPrefs {
            monitor: Some(DISPLAY2.into()),
            full_screen: true,
        };
        let primary = monitor(r"\\.\DISPLAY1", 0, 1920, 1080, true);
        let large = PanelSize {
            width: 2560,
            height: 1440,
        };
        // On its display and locked, with `shown` on it, and then without
        // the display: what is on screen is what is tried first.
        let without_display = |desk: &mut Desk, shown: &str| {
            let (panel, background) = Desk::panel(&desk.folders, shown, "mine.yaml", large);
            desk.panel = panel;
            desk.background = background;
            desk.tap("lock");
            let on_screen = desk.shown().map(str::to_string);
            let follow = follow_with_app(
                &saved,
                std::slice::from_ref(&primary),
                &desk.folders,
                desk.panel.last_template(),
                on_screen.as_deref(),
            );
            assert_eq!(follow.size, PANEL_SIZE);
            desk.panel
                .show_for_display(
                    follow.size,
                    follow.template.name.as_deref(),
                    &follow.template.package,
                )
                .expect("what it gives fits");
            assert_eq!(desk.panel.size(), PANEL_SIZE);
        };
        let mut desk = Desk::new("locked-display", &[]);
        // Twenty columns need 1456px: they fit the display, not the window.
        std::fs::create_dir(desk.root.join("user/big")).unwrap();
        desk.write("big/template.yaml", &columns_template(20).replace(
            "components: [] }",
            "components: [ { id: lock, position: { row: 0, col: 0 }, action: \"app.toggle_lock\", label: \"Lock\" } ] }",
        ));

        // One that fits the window stays, locked.
        without_display(&mut desk, "mist.yaml");
        assert_eq!(desk.shown(), Some("mist.yaml"));
        assert!(desk.panel.is_locked());
        desk.assert_chosen_kept();

        // One that does not gives way to the user's, which is not locked.
        without_display(&mut desk, "big/");
        assert_eq!(desk.shown(), Some("mine.yaml"));
        assert!(!desk.panel.is_locked());
        desk.assert_chosen_kept();
    }

    #[test]
    fn a_mended_template_comes_with_a_reload() {
        let mut desk = Desk::new("mended", &[("game.exe", "fog.yaml")]);
        desk.write("fog.yaml", "pages: nope\n");
        assert!(!desk.go_to(app("game.exe")));
        assert_eq!(desk.shown(), Some("mine.yaml"));

        // Mended with the game still in front: the folder is read again.
        desk.write("fog.yaml", KEEPS_RUNNING);
        assert!(!desk.see(app("game.exe")));
        assert_eq!(desk.shown(), Some("mine.yaml"));
        assert!(desk.settle());
        assert_eq!(desk.shown(), Some("fog.yaml"));
        desk.assert_chosen_kept();
    }

    // --- The displays, and what waits for the lock ---

    /// The primary display, of 1920×1080, and with `large` another of 2560×1440.
    fn displays(large: bool) -> Vec<MonitorInfo> {
        let display = |id: &str, x, width, height, primary| MonitorInfo {
            id: Some(id.into()),
            x,
            y: 0,
            width,
            height,
            scale: 1.0,
            primary,
        };
        let mut all = vec![display(r"\\.\DISPLAY1", 0, 1920, 1080, true)];
        if large {
            all.push(display(LARGE, 1920, 2560, 1440, false));
        }
        all
    }

    const LARGE: &str = r"\\.\DISPLAY2";

    const LARGE_SIZE: PanelSize = PanelSize {
        width: 2560,
        height: 1440,
    };

    fn follow_panel(desk: &mut Desk, large: bool) {
        let wanted = desk.follow.lock().unwrap().wanted().map(str::to_string);
        crate::displays::follow_panel(
            &desk.folders,
            wanted.as_deref(),
            &mut desk.panel,
            &displays(large),
        )
        .unwrap();
    }

    #[test]
    fn a_display_that_comes_back_to_a_locked_panel_waits_for_the_lock() {
        let mut desk = Desk::new("held-back", &[]);
        desk.write("big.yaml", &columns_template(20));
        (desk.panel, desk.background) =
            Desk::panel(&desk.folders, "mist.yaml", "big.yaml", PANEL_SIZE);
        desk.panel.set_display(DisplayPrefs {
            monitor: Some(LARGE.into()),
            full_screen: true,
        });
        desk.tap("lock");

        // Its display is back, with room for the user's template: locked, the
        // panel only takes the size.
        follow_panel(&mut desk, true);
        assert_eq!(desk.shown(), Some("mist.yaml"));
        assert_eq!(desk.panel.size(), LARGE_SIZE);
        assert!(desk.panel.is_locked() && desk.panel.is_held_back());

        desk.tap("lock");
        follow_panel(&mut desk, true);
        assert_eq!(desk.shown(), Some("big.yaml"));
        assert!(!desk.panel.is_held_back() && !desk.panel.is_for_app());
    }

    #[test]
    fn a_locked_panel_that_changes_nothing_has_nothing_to_catch_up_with() {
        let mut desk = Desk::new("not-held-back", &[]);
        desk.tap("lock");
        follow_panel(&mut desk, false);
        assert_eq!(desk.shown(), Some("mine.yaml"));
        assert!(desk.panel.is_locked() && !desk.panel.is_held_back());
    }

    #[test]
    fn the_displays_bring_the_template_of_the_application_and_leaving_takes_it() {
        let mut desk = Desk::new("display-app", &[("game.exe", "big.yaml")]);
        desk.write("big.yaml", &columns_template(20));
        desk.panel.set_display(DisplayPrefs {
            monitor: Some(LARGE.into()),
            full_screen: true,
        });
        // Too wide for the window, it waits for its display.
        assert!(!desk.go_to(app("game.exe")));
        assert_eq!(desk.shown(), Some("mine.yaml"));

        follow_panel(&mut desk, true);
        assert_eq!(desk.shown(), Some("big.yaml"));
        assert!(desk.panel.is_for_app());
        follow_panel(&mut desk, false);
        assert_eq!(desk.shown(), Some("mine.yaml"));
        assert!(!desk.panel.is_for_app());

        follow_panel(&mut desk, true);
        assert!(desk.go_to(Front::Desktop));
        assert_eq!(desk.shown(), Some("mine.yaml"));
        assert_eq!(desk.panel.last_template(), Some("mine.yaml"));
    }

    #[test]
    fn a_picked_display_is_judged_by_the_chosen_template() {
        let resize = |desk: &mut Desk, size| {
            let wanted = desk.follow.lock().unwrap().wanted().map(str::to_string);
            crate::commands::resize_panel(&desk.folders, wanted.as_deref(), &mut desk.panel, size)
        };
        let small = PanelSize {
            width: 600,
            height: 400,
        };
        let mut desk = Desk::new("picked", &[("game.exe", "ten.yaml")]);
        desk.write("ten.yaml", &crate::templates::ten_columns_template());
        assert!(desk.go_to(app("game.exe")));
        assert_eq!(desk.shown(), Some("ten.yaml"));

        // The application's does not fit there, and the user's does.
        assert_eq!(resize(&mut desk, small), Ok(()));
        assert_eq!(desk.shown(), Some("mine.yaml"));
        assert_eq!(desk.panel.size(), small);
        assert!(!desk.panel.is_for_app());
        assert_eq!(resize(&mut desk, PANEL_SIZE), Ok(()));
        assert!(desk.settle());
        assert_eq!(desk.shown(), Some("ten.yaml"));

        // Locked, what is on screen decides.
        desk.write("mine.yaml", &columns_template(3));
        desk.follow.lock().unwrap().set_associations(Vec::new());
        assert!(desk.settle());
        assert_eq!(desk.shown(), Some("mine.yaml"));
        let (panel, _) = Desk::panel(&desk.folders, "mist.yaml", "ten.yaml", PANEL_SIZE);
        desk.panel = panel;
        desk.panel.set_for_app(true);
        let refused = resize(&mut desk, small).unwrap_err();
        assert!(
            refused.starts_with("`ten` does not fit this display: "),
            "{refused}"
        );
        desk.tap("lock");
        assert_eq!(resize(&mut desk, small), Ok(()));
        assert_eq!(desk.shown(), Some("mist.yaml"));
        assert!(desk.panel.is_locked());
    }

    #[test]
    fn a_template_that_was_edited_stays_while_no_application_has_one() {
        // The one on screen no longer loads: going from one window to another
        // is no reason to find out.
        let mut desk = Desk::new("edited", &[]);
        desk.write("mine.yaml", "pages: nope");
        let shown = desk.panel.render().generation;
        for front in [app("browser.exe"), app("chat.exe"), Front::Desktop] {
            assert!(!desk.go_to(front));
        }
        assert_eq!(desk.panel.render().generation, shown);

        // Nor with one whose template is not there.
        desk.follow
            .lock()
            .unwrap()
            .set_associations(vec![association("game.exe", "gone.yaml")]);
        assert!(!desk.go_to(app("game.exe")));
        assert_eq!(desk.panel.render().generation, shown);
    }

    #[test]
    fn the_application_is_named_only_with_its_template_on_the_panel() {
        let mut follow = AppFollow::new(vec![association("game.exe", "mist.yaml")]);
        let start = Instant::now();
        assert_eq!(app_on_panel(&follow, Some("mist.yaml")), None);
        follow.see(app("game.exe"), true, start);
        follow.see(app("game.exe"), true, start + Duration::from_secs(1));
        assert_eq!(
            app_on_panel(&follow, Some("mist.yaml")).as_deref(),
            Some("game.exe")
        );
        assert_eq!(app_on_panel(&follow, Some("mine.yaml")), None);
        assert_eq!(app_on_panel(&follow, None), None);
    }

    #[test]
    fn a_template_picked_by_hand_is_not_the_application_s() {
        let mut desk = Desk::new("by-hand", &[("game.exe", "mist.yaml")]);
        assert!(desk.go_to(app("game.exe")));
        assert!(desk.panel.is_for_app());
        let package = desk.folders.read("chat.yaml").unwrap();
        desk.panel.switch_template("chat.yaml", &package).unwrap();
        assert!(!desk.panel.is_for_app());
    }
}
