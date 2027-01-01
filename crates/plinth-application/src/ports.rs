//! Outbound ports: **consumer-defined traits**. The application layer declares
//! here what it needs from the world; infra implements them. The dependency
//! direction is inverted: infra → application, never the other way around.

use std::collections::BTreeMap;
use std::path::Path;
use std::time::Duration;

use plinth_domain::{
    ActionCatalog, ComponentId, GameAction, KeyBinding, LauncherName, LocalTime, MemoryUse,
    ScanCode, Template, Values, WidgetName,
};

use crate::app_templates::{Association, Front, OpenApp, Run};
use crate::devices::{Devices, UprightBar};
use crate::plan::Plan;
use crate::widgets::Stopped;

/// Value of a key event at the input level: pressed or released.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyValue {
    Down,
    Up,
}

/// An atomic input event the application layer hands to `InputSender`. It is
/// deliberately low-level: timing (holds and gaps) is orchestrated by the
/// runner of a `KeyBinding` using the `Clock`, not by the adapter, so it is
/// testable with a fake clock.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KeyEvent {
    pub code: ScanCode,
    pub value: KeyValue,
}

impl KeyEvent {
    pub fn down(code: ScanCode) -> Self {
        Self {
            code,
            value: KeyValue::Down,
        }
    }

    pub fn up(code: ScanCode) -> Self {
        Self {
            code,
            value: KeyValue::Up,
        }
    }
}

/// Why a key was not sent.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum InputError {
    /// The system has no key for `code`.
    #[error("scancode {} has no Windows key: Plinth does not know how to send it", code.get())]
    NoKey { code: ScanCode },
    /// The system took only `sent` of `total` events.
    #[error("SendInput delivered {sent} of {total} events")]
    Refused { sent: usize, total: usize },
    /// What the system says.
    #[error("{0}")]
    System(String),
}

#[derive(Debug, thiserror::Error)]
pub enum ResolveError {
    #[error("action `{0}` exists but has no key bound to it")]
    NotBound(GameAction),
    #[error("keybind provider error: {0}")]
    Provider(String),
}

#[derive(Debug, thiserror::Error)]
#[error("error refreshing keybinds: {0}")]
pub struct ProviderError(pub String);

pub use crate::template_error::TemplateError;

/// What is wrong with a file Plinth keeps.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{file} {problem}")]
pub struct StoreError {
    /// Its name, without its folder.
    pub file: &'static str,
    pub problem: StoreProblem,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum StoreProblem {
    /// It is there and cannot be read: what the system says.
    #[error("cannot be read: {0}")]
    Unreadable(String),
    /// It is not written as it has to be: what its reader says.
    #[error("is not valid: {0}")]
    NotValid(String),
    /// The application called `name` in it has no program.
    #[error("is not valid: `{name}` has no program")]
    NoProgram { name: String },
    /// What the system says.
    #[error("could not be written: {0}")]
    NotWritten(String),
}

#[derive(Debug, thiserror::Error)]
#[error("window placement error: {0}")]
pub struct PlacementError(pub String);

#[derive(Debug, thiserror::Error)]
#[error("display watch error: {0}")]
pub struct WatchError(pub String);

#[derive(Debug, thiserror::Error)]
#[error("single instance check failed: {0}")]
pub struct InstanceError(pub String);

/// Why a launcher did not open.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum LaunchError {
    /// It is not among those the panel shows.
    #[error("no launcher `{0}` is shown")]
    NotShown(LauncherName),
    /// The system did not open it, and `why` is what it says.
    #[error("{name} could not be opened: {why}")]
    NotOpened { name: LauncherName, why: String },
}

/// Emits input events to the system. *(Real architectural weight: per-OS
/// portability; the concrete impl depends on the operating system.)*
pub trait InputSender {
    fn emit(&self, events: &[KeyEvent]) -> Result<(), InputError>;

    /// `keys` are up already, let go on the keyboard: this sender has them down
    /// no more, and does not send them. Only one that another panel put down
    /// since goes up, if nobody wants it.
    fn forget(&self, _keys: &[ScanCode]) {}

    /// Sends again the keys that were to go up and the system did not take.
    /// Nothing for a sender that does not know which they are.
    fn retry(&self) -> Result<(), InputError> {
        Ok(())
    }
}

/// Resolves game actions to keys by reading the game's real configuration.
/// *(Real weight: everything SC-specific lives here. Game #2 = a new impl; the
/// core does not change.)*
pub trait GameKeybindProvider {
    /// The keys bound to `action`, with no gap between strokes.
    fn resolve(&self, action: &GameAction) -> Result<KeyBinding, ResolveError>;
    fn refresh(&mut self) -> Result<(), ProviderError>;
    /// The catalog of known actions. Feeds the domain's authority at the
    /// composition root.
    fn catalog(&self) -> ActionCatalog;
}

/// Loads an **already-validated** template (shape + catalog + invariants). The
/// `serde`/parsing stays internal to infra: this port only exposes the domain
/// aggregate.
pub trait TemplateSource {
    fn load(&self, reference: &str) -> Result<Template, TemplateError>;
}

/// Injectable clock: deterministic timing in tests.
pub trait Clock {
    fn sleep(&self, dur: Duration);
}

/// Tells whether a key is down on the keyboard now, whoever put it there:
/// the user's own keyboard or Plinth. Asked only for the key of a chord a
/// `hold` keeps down, never for its modifiers, and only while it is held.
/// Asked from the thread that watches the held keys, with the panel taken.
pub trait KeyStateReader: Send + Sync {
    fn is_down(&self, key: ScanCode) -> bool;
}

/// What the keyboard in use has written on a key that types something: `Ñ` on
/// the one a template calls `;`. `None` for a key that types nothing, or when
/// nothing says it.
pub trait KeyLabels: Send + Sync {
    fn label(&self, code: ScanCode) -> Option<String>;
}

/// What a loop sends, over and over: its body, already compiled to keys
/// and waits only, and the time from the start of one turn to the start of
/// the next. A body that takes longer starts its next turn as soon as it
/// ends.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LoopJob {
    pub plan: Plan,
    pub every: Duration,
}

/// Runs the loops and repeats of the buttons away from the press that
/// started them, each until it is stopped. Called with the panel taken, so
/// no method waits for a loop to end.
pub trait Background: Send + Sync {
    /// Starts running `job` for the button `id`, in place of what ran for it.
    fn start(&self, id: ComponentId, job: LoopJob);
    /// Tells the loop of `id` to stop; it sends nothing more. Does not wait.
    fn stop(&self, id: &ComponentId);
    /// Tells every loop to stop.
    fn stop_all(&self);
}

/// A `Background` that runs nothing: the default of the panel until loops
/// arrive.
#[derive(Debug, Clone, Copy, Default)]
pub struct NoBackground;

impl Background for NoBackground {
    fn start(&self, _id: ComponentId, _job: LoopJob) {}
    fn stop(&self, _id: &ComponentId) {}
    fn stop_all(&self) {}
}

/// The launchers a template's `app.launch:<name>` opens, by name: the ones
/// the user defined or Plinth ships. A template only names one; what it
/// opens lives here, outside every template. Asked with the panel taken
/// for `shows`, and once the panel is let go for `launch`.
pub trait Launchers: Send + Sync {
    /// Whether the launcher `name` is shown: defined, not hidden by the
    /// user, and able to open. A button of one that is not shown is not on
    /// the panel.
    fn shows(&self, name: &LauncherName) -> bool;
    /// Every launcher there is, shown or not, in the order of the list.
    fn names(&self) -> Vec<LauncherName>;
    /// Opens the launcher `name`. One that is not shown does not open.
    fn launch(&self, name: &LauncherName) -> Result<(), LaunchError>;
}

/// `Launchers` with none: it shows no launcher and opens none. The default
/// of the panel until the composition root reads the user's.
#[derive(Debug, Clone, Copy, Default)]
pub struct NoLaunchers;

impl Launchers for NoLaunchers {
    fn shows(&self, _name: &LauncherName) -> bool {
        false
    }

    fn names(&self) -> Vec<LauncherName> {
        Vec::new()
    }

    fn launch(&self, name: &LauncherName) -> Result<(), LaunchError> {
        Err(LaunchError::NotShown(name.clone()))
    }
}

/// Where the panel goes: the display the user chose, by its system name, and
/// whether it covers that display. The default, no display, is the 900×300
/// window on the primary one.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DisplayPrefs {
    pub monitor: Option<String>,
    pub full_screen: bool,
}

/// The side of a page key the user chose. It only counts with
/// [`Layout::FixedKeys`], and only where the template fits with it: elsewhere
/// the panel uses the largest smaller one that does. A template's
/// `size.button.min` larger than it still wins (`Template::key_px`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum KeySize {
    /// 64px, the default `size.button.min`: every template is checked
    /// against it, whatever the user chose.
    #[default]
    Small,
    Medium,
    Large,
}

impl KeySize {
    /// The side of the key, in logical pixels.
    pub fn px(self) -> u16 {
        match self {
            Self::Small => 64,
            Self::Medium => 80,
            Self::Large => 96,
        }
    }
}

/// How a page lays out its buttons. Both take the template's grid, and a
/// template that fits [`KeySize::Small`] keys is taken in both.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Layout {
    /// The page's grid stretches over the whole page area, whatever the key
    /// size, and the icon and label grow with the button.
    #[default]
    Fill,
    /// Square keys of one size, as many as fit, centred, the
    /// cells without a button shown as empty slots.
    FixedKeys,
}

/// How the panel moves: always animated, as the system asks, or always reduced.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Motion {
    /// Slides and zooms even when the system asks for less motion.
    #[default]
    Always,
    /// Slides and zooms unless the system asks for less motion, then fades.
    System,
    /// Fades, as with the system's "reduce motion", even when the system animates.
    Reduced,
}

/// How much the moving pictures of a template move: its backgrounds and those of its keys.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum MovingPictures {
    /// As they are drawn.
    #[default]
    Quality,
    /// At about ten frames a second, those that can be slowed.
    Balanced,
    /// They stand still.
    Performance,
}

/// Persisted user preferences.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Prefs {
    pub sidebar_side: plinth_domain::SidebarSide,
    pub last_template: Option<String>,
    pub display: DisplayPrefs,
    pub key_size: KeySize,
    pub layout: Layout,
    pub motion: Motion,
    pub moving_pictures: MovingPictures,
    /// Whether the mouse is kept off the panel while it is full screen on a
    /// display that is not the main one. On unless the user turns it off.
    pub keep_mouse_off: bool,
    /// Whether the windows of other applications are kept off the panel while
    /// it is full screen on a display that is not the main one. On unless the
    /// user turns it off.
    pub keep_windows_off: bool,
    /// Whether the panel is shown on this computer. On unless the user takes it
    /// off.
    pub panel_on_screen: bool,
    /// Where the sidebar goes on a device held upright. The panel of this
    /// computer neither uses it nor keeps it.
    pub upright_bar: UprightBar,
    /// The language chosen for Plinth and its templates; `None` follows the
    /// system.
    pub language: Option<plinth_domain::LanguageTag>,
}

/// Preferences store. *(Lightweight; collapsible to a direct infra call.)*
pub trait ConfigStore {
    fn load(&self) -> Result<Prefs, StoreError>;
    fn save(&self, prefs: &Prefs) -> Result<(), StoreError>;
}

impl<S: ConfigStore + ?Sized> ConfigStore for Box<S> {
    fn load(&self) -> Result<Prefs, StoreError> {
        (**self).load()
    }

    fn save(&self, prefs: &Prefs) -> Result<(), StoreError> {
        (**self).save(prefs)
    }
}

/// What came of taking something to the bin.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Binned {
    /// It is in the bin.
    Done,
    /// It cannot be recycled, so it was left where it was.
    NoBin,
    /// The system asked before losing it, and the answer was no.
    Kept,
}

/// Why something did not go to the bin.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{0}")]
pub struct BinError(pub String);

/// Where what the user deletes goes, to be taken back from there.
pub trait Bin: Send + Sync {
    /// Takes `path` there, a file or a folder whole. What the system asks goes
    /// over the window `owner`.
    fn put(&self, path: &Path, owner: Option<isize>) -> Result<Binned, BinError>;
}

/// Where the template of each application is kept.
pub trait ApplicationsStore: Send + Sync {
    /// Those there are now; none when nothing was ever kept.
    fn load(&self) -> Result<Vec<Association>, StoreError>;
    /// Keeps `all` in place of what there was.
    fn save(&self, all: &[Association]) -> Result<(), StoreError>;
}

/// Where the devices that were paired are kept.
pub trait DeviceStore: Send + Sync {
    /// Those there are now; [`Devices::default`] when nothing was ever kept.
    fn load(&self) -> Result<Devices, StoreError>;
    /// Keeps `all` in place of what there was. What cannot be read is not
    /// written over.
    fn save(&self, all: &Devices) -> Result<(), StoreError>;
    /// Takes what cannot be read out of the way, and keeps it.
    fn set_aside(&self) -> Result<(), StoreError>;
}

/// Where what the user chose of the plugins is kept.
pub trait PluginStore: Send + Sync {
    /// What there is now; nothing when nothing was ever chosen. One that cannot be
    /// understood is put aside, and there is nothing either: Plinth starts all the same.
    fn load(&self) -> Result<PluginPrefs, StoreError>;
    /// Keeps `prefs` in place of what there was, and only what is not as it comes.
    fn save(&self, prefs: &PluginPrefs) -> Result<(), StoreError>;
}

/// What the user chose of the plugins, those this Plinth does not have included.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct PluginPrefs {
    pub plugins: BTreeMap<WidgetName, OnePlugin>,
}

/// What the user chose of one of them. By default it is on, with its settings as they come.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct OnePlugin {
    /// The user turned it off.
    pub off: bool,
    /// It stopped by itself, and it is off until the user turns it on.
    pub stopped: Option<Stopped>,
    /// It stopped, and nobody has been told yet.
    pub untold: bool,
    /// The user's own values, also those its card would not take.
    pub settings: Values,
}

/// Which applications are open, for the user to pick one.
pub trait OpenApps: Send + Sync {
    /// One for each program, in the order to show them.
    fn open(&self) -> Vec<OpenApp>;
    /// How the program at `path` is called, for people.
    fn label_of(&self, path: &Path) -> String;
}

/// Reads which application the user has in front.
pub trait FrontAppReader: Send {
    fn front(&mut self) -> Front;
    /// Whether the program of `run` is still open.
    fn is_running(&self, run: &Run) -> bool;
}

/// Shows the panel window at its most recent position and size, restored
/// if the system minimized it, without activating it: the panel never
/// takes the focus.
pub trait WindowPlacement {
    fn show_without_focus(&self) -> Result<(), PlacementError>;
}

/// Tells when the system's displays change: one connected or removed, or
/// a resolution changed. Says nothing of what changed.
pub trait DisplayWatcher {
    /// Starts watching; `on_change` is called, from any thread, after
    /// every change. Returns once watching has started. Called once per
    /// process.
    fn watch(&self, on_change: Box<dyn Fn() + Send + 'static>) -> Result<(), WatchError>;
}

/// How the system calls its displays, for the user to recognise them.
pub trait DisplayNames {
    /// The name of each display that has one (`ZeroMOD`), by the id the
    /// system gives it (`\\.\DISPLAY2`). Empty when the system does not say.
    fn names(&self) -> BTreeMap<String, String>;
}

/// What the system says of whether the panel can be seen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScreenNotice {
    /// The displays went off, or came back on. Dimmed ones are on.
    DisplaysOff(bool),
    /// The session was locked, or unlocked.
    Locked(bool),
    /// Somebody is in front of the session again: its displays are on and it
    /// is not locked, whatever was said before.
    Connected,
}

/// Tells when the displays go off or on and the session is locked or
/// unlocked.
pub trait ScreenWatcher {
    /// Starts watching; `on_notice` is called, from any thread, with every
    /// notice. Returns once watching has started. Called once per process.
    fn watch(
        &self,
        on_notice: Box<dyn Fn(ScreenNotice) + Send + 'static>,
    ) -> Result<(), WatchError>;
}

/// Puts the mouse pointer back where it was before a finger touched the
/// panel. A touch on the screen moves the pointer to the point touched, and a
/// game that aims with it, such as a WoW `[@cursor]` macro, would read the
/// panel's position. Called from any thread, so it must not wait on the
/// panel.
pub trait CursorKeeper: Send + Sync {
    fn restore(&self);
}

/// A `CursorKeeper` that never moves the pointer: the platforms without one,
/// and the default of the panel.
#[derive(Debug, Clone, Copy, Default)]
pub struct NoCursorKeeper;

impl CursorKeeper for NoCursorKeeper {
    fn restore(&self) {}
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("could not read the system: {0}")]
pub struct ReadError(pub String);

/// Reads what the buttons show from the system Plinth runs on. Asked from
/// the thread that reads the sources, with the panel taken, so every
/// method answers at once. A reading never sends anything.
pub trait SystemReadings: Send + Sync {
    /// The local time of the system, as its clock and calendar show it.
    fn local_time(&self) -> Result<LocalTime, ReadError>;

    /// The load of the whole CPU since the call before, 0 to 100: `None`
    /// if no time has passed that can be measured.
    fn cpu_load(&self) -> Result<Option<u8>, ReadError>;

    /// How much memory the system has, and how much of it is free.
    fn memory(&self) -> Result<MemoryUse, ReadError>;
}

/// `SystemReadings` that read nothing: every reading fails, so every value
/// shows as not read. The default of the panel, and the platforms Plinth
/// does not read.
#[derive(Debug, Clone, Copy, Default)]
pub struct NoReadings;

impl SystemReadings for NoReadings {
    fn local_time(&self) -> Result<LocalTime, ReadError> {
        Err(not_read())
    }

    fn cpu_load(&self) -> Result<Option<u8>, ReadError> {
        Err(not_read())
    }

    fn memory(&self) -> Result<MemoryUse, ReadError> {
        Err(not_read())
    }
}

/// What every reading of `NoReadings` fails with.
fn not_read() -> ReadError {
    ReadError("this platform is not read".into())
}

/// Held by the only Plinth running; dropping it lets another one start.
pub trait InstanceLock: Send + Sync {}

/// Claims the right to be the only Plinth running for this user.
pub trait SingleInstance {
    /// `Ok(Some(lock))`: this is the first one, and stays so while `lock` lives.
    /// `Ok(None)`: another Plinth already holds it.
    fn claim(&self) -> Result<Option<Box<dyn InstanceLock>>, InstanceError>;
}

#[cfg(test)]
mod tests {
    use super::*;

    fn launcher(name: &str) -> LauncherName {
        LauncherName::new(name).unwrap()
    }

    /// What each error says in the log: the reason alone, without the layer it
    /// comes from.
    #[test]
    fn a_launch_error_says_why_in_english() {
        use LaunchError::*;
        for (error, says) in [
            (
                NotShown(launcher("discord")),
                "no launcher `discord` is shown",
            ),
            (
                NotOpened {
                    name: launcher("chrome"),
                    why: "The system cannot find the file specified. (0x80070002)".into(),
                },
                "chrome could not be opened: The system cannot find the file specified. (0x80070002)",
            ),
        ] {
            assert_eq!(error.to_string(), says, "{error:?}");
        }
    }

    #[test]
    fn an_input_error_says_why_in_english() {
        use InputError::*;
        for (error, says) in [
            (
                NoKey {
                    code: ScanCode::new(200),
                },
                "scancode 200 has no Windows key: Plinth does not know how to send it",
            ),
            (
                Refused { sent: 1, total: 4 },
                "SendInput delivered 1 of 4 events",
            ),
            (
                System("the input layer is gone".into()),
                "the input layer is gone",
            ),
        ] {
            assert_eq!(error.to_string(), says, "{error:?}");
        }
    }

    #[test]
    fn a_store_error_says_which_file_and_why_in_english() {
        use StoreProblem::*;
        for (file, problem, says) in [
            (
                "applications.json",
                Unreadable("Access is denied. (os error 5)".into()),
                "applications.json cannot be read: Access is denied. (os error 5)",
            ),
            (
                "applications.json",
                NotValid("expected value at line 1 column 1".into()),
                "applications.json is not valid: expected value at line 1 column 1",
            ),
            (
                "applications.json",
                NoProgram { name: "Map".into() },
                "applications.json is not valid: `Map` has no program",
            ),
            (
                "prefs.json",
                NotWritten("There is not enough space on the disk. (os error 112)".into()),
                "prefs.json could not be written: \
                 There is not enough space on the disk. (os error 112)",
            ),
        ] {
            let error = StoreError { file, problem };
            assert_eq!(error.to_string(), says, "{error:?}");
        }
    }

    #[test]
    fn key_sizes_in_pixels() {
        assert_eq!(KeySize::Small.px(), 64);
        assert_eq!(KeySize::Medium.px(), 80);
        assert_eq!(KeySize::Large.px(), 96);
        assert_eq!(KeySize::default(), KeySize::Small);
    }

    #[test]
    fn no_readings_reads_nothing() {
        let readings: &dyn SystemReadings = &NoReadings;
        let not_read = ReadError("this platform is not read".into());
        assert_eq!(readings.local_time(), Err(not_read.clone()));
        assert_eq!(readings.cpu_load(), Err(not_read.clone()));
        assert_eq!(readings.memory(), Err(not_read));
    }

    #[test]
    fn a_boxed_config_store_is_the_store_inside() {
        use crate::testing::InMemoryConfigStore;
        use std::sync::{Arc, Mutex};

        /// One the test keeps seeing once it is in its box.
        struct Shared(Arc<Mutex<InMemoryConfigStore>>);

        impl ConfigStore for Shared {
            fn load(&self) -> Result<Prefs, StoreError> {
                self.0.lock().unwrap().load()
            }

            fn save(&self, prefs: &Prefs) -> Result<(), StoreError> {
                self.0.lock().unwrap().save(prefs)
            }
        }

        let inside = Arc::new(Mutex::new(InMemoryConfigStore::default()));
        let boxed: Box<dyn ConfigStore + Send> = Box::new(Shared(Arc::clone(&inside)));
        let before = boxed.load().unwrap();
        assert_eq!(before, inside.lock().unwrap().load().unwrap());

        let other = Prefs {
            last_template: Some("mist/".into()),
            ..before
        };
        boxed.save(&other).unwrap();
        assert_eq!(inside.lock().unwrap().saves(), 1);
        assert_eq!(inside.lock().unwrap().load().unwrap(), other);
        assert_eq!(boxed.load().unwrap(), other);
    }

    #[test]
    fn display_watcher_is_object_safe() {
        use crate::testing::FakeDisplayWatcher;
        use std::sync::atomic::{AtomicUsize, Ordering};
        use std::sync::Arc;

        let fake = FakeDisplayWatcher::default();
        let watcher: &dyn DisplayWatcher = &fake;
        let calls = Arc::new(AtomicUsize::new(0));
        let counter = Arc::clone(&calls);
        watcher
            .watch(Box::new(move || {
                counter.fetch_add(1, Ordering::SeqCst);
            }))
            .unwrap();

        fake.fire();

        assert_eq!(calls.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn display_names_is_object_safe() {
        use crate::testing::FakeDisplayNames;
        use std::collections::BTreeMap;

        let given = BTreeMap::from([(r"\\.\DISPLAY2".to_string(), "ZeroMOD".to_string())]);
        let names: Box<dyn DisplayNames> = Box::new(FakeDisplayNames(given.clone()));

        assert_eq!(names.names(), given);
    }

    #[test]
    fn screen_watcher_is_object_safe() {
        use crate::testing::FakeScreenWatcher;
        use std::sync::mpsc;

        let fake = FakeScreenWatcher::default();
        let watcher: &dyn ScreenWatcher = &fake;
        let (heard, notices) = mpsc::channel();
        watcher
            .watch(Box::new(move |notice| {
                let _ = heard.send(notice);
            }))
            .unwrap();

        fake.send(ScreenNotice::DisplaysOff(true));
        fake.send(ScreenNotice::Connected);

        assert_eq!(
            notices.try_iter().collect::<Vec<_>>(),
            [ScreenNotice::DisplaysOff(true), ScreenNotice::Connected]
        );
    }

    #[test]
    fn front_app_reader_is_object_safe() {
        use crate::testing::FakeFrontApp;

        let mut fake = FakeFrontApp {
            front: Front::Desktop,
            running: true,
        };
        let reader: &mut dyn FrontAppReader = &mut fake;
        let run = Run { pid: 7, started: 1 };

        assert_eq!(reader.front(), Front::Desktop);
        assert!(reader.is_running(&run));
    }

    #[test]
    fn applications_store_is_object_safe() {
        use crate::app_templates::AppName;
        use crate::testing::InMemoryApplications;
        use std::sync::Arc;

        let game = Association {
            app: AppName::new("game.exe").unwrap(),
            label: "The game".into(),
            template: "mist/".into(),
        };
        let fake = Arc::new(InMemoryApplications::new(vec![game.clone()]));
        let store: Arc<dyn ApplicationsStore> = Arc::clone(&fake) as _;

        assert_eq!(store.load().unwrap(), [game]);
        store.save(&[]).unwrap();
        assert_eq!(store.load().unwrap(), []);
        assert_eq!(fake.saves(), 1);
    }

    #[test]
    fn open_apps_is_object_safe() {
        use crate::app_templates::AppName;
        use crate::testing::FakeOpenApps;
        use std::sync::Arc;

        let game = OpenApp {
            app: AppName::new("game.exe").unwrap(),
            label: "The game".into(),
            title: "The game - Level 3".into(),
        };
        let apps: Arc<dyn OpenApps> = Arc::new(FakeOpenApps(vec![game.clone()]));

        assert_eq!(apps.open(), [game]);
    }
}
