//! What the tests of several panels have in common: the panels of some devices,
//! as the application makes them, with their choices kept where `devices.json`
//! is, and somebody who looks at which panels are taken.
//!
//! They send to the real keyboard, so no test presses anything on them that
//! sends a key: a loop goes to a background that only writes it down.

use std::sync::{Arc, Mutex, Weak};

use plinth_application::ports::{KeySize, LaunchError, Launchers, Layout, LoopJob, Motion};
use plinth_application::testing::{InMemoryDevices, RecordingBackground};
use plinth_application::{
    Background, ConfigStore, Device, DeviceId, DevicePrefs, DeviceStore, Devices, HubSender,
    KeyHub, PanelId, UprightBar,
};
use plinth_domain::{ComponentId, Gesture, LauncherName, PanelSize, SidebarSide};
use plinth_infra::clock::SystemClock;
use plinth_infra::devices_fs::DeviceConfig;
use plinth_infra::keybinds_static::StaticKeybindProvider;

use crate::commands::{AppPanel, Outputs, Sender};
use crate::panel::{NavIntentDto, Panel, PANEL_SIZE};
use crate::panels::{Changed, DevicePanel, KeptDevices, Panels};
use crate::press_gate::PressGate;
use crate::templates::TemplateFolders;

/// `farm` loops F and `notes` opens something, which asks who opens it every time
/// the template is shown; a second page, with a label in Spanish; and the lock.
pub(crate) const KEEPS_RUNNING: &str = r#"schema_version: "1.0"
metadata: { game: "World of Warcraft", version: "1.0", author: "plinth" }
pages:
  - id: main
    components:
      - { id: farm, position: { row: 0, col: 0 }, loop: { keys: "f", every_ms: 1000 }, label: "Farm" }
      - { id: notes, position: { row: 0, col: 1 }, action: "app.launch:notes", label: "Notes" }
  - id: more
    components:
      - { id: map, position: { row: 0, col: 0 }, keys: "m", label: "Map", languages: { es: { label: "Mapa" } } }
sidebar:
  default_side: right
  components:
    - { id: lock, position: { row: 0, col: 0 }, action: "app.toggle_lock", label: "Lock" }
"#;

/// The way out of `tools`, where the lock is, is `apps`, which goes with the
/// launcher `notes`, and the folder with it.
pub(crate) const LOCK_IN_TOOLS: &str = r#"schema_version: "1.0"
metadata: { game: "World of Warcraft", version: "1.0", author: "plinth" }
pages:
  - id: main
    components:
      - { id: map, position: { row: 0, col: 0 }, keys: "m", label: "Map" }
      - { id: tools, position: { row: 0, col: 1 }, action: "app.open_folder:tools", label: "Tools" }
  - id: apps
    components:
      - { id: notes, position: { row: 0, col: 0 }, action: "app.launch:notes", long_press: { action: "app.go_to_page:main" }, disabled_when_locked: false, label: "Notes" }
folders:
  - id: tools
    after_press: stay
    pages:
      - id: first
        components:
          - { id: lock, position: { row: 0, col: 0 }, action: "app.toggle_lock", label: "Lock" }
          - { id: out, position: { row: 0, col: 1 }, action: "app.go_to_page:apps", disabled_when_locked: false, label: "Out" }
sidebar: { default_side: right, components: [] }
"#;

/// Whether a panel is taken now; `None` once it is gone.
type IsTaken = Box<dyn Fn() -> Option<bool> + Send + Sync>;

/// Looks at which panels are taken: every time one is asked something while it
/// changes, only that one may be; and as one is told, none.
#[derive(Default)]
pub(crate) struct Eyes {
    panels: Mutex<Vec<IsTaken>>,
    /// How many were taken at each look with a panel in hand.
    changing: Mutex<Vec<usize>>,
    telling: Mutex<Vec<usize>>,
}

impl Eyes {
    /// Looks at `panel` too.
    pub(crate) fn watch<T: Send + 'static>(&self, panel: &Arc<Mutex<T>>) {
        let panel = Arc::downgrade(panel);
        self.watch_with(move || Some(panel.upgrade()?.try_lock().is_err()));
    }

    fn watch_device(&self, device: &Arc<DevicePanel>) {
        let device: Weak<DevicePanel> = Arc::downgrade(device);
        self.watch_with(move || Some(device.upgrade()?.panel.try_lock().is_err()));
    }

    fn watch_with(&self, is_taken: impl Fn() -> Option<bool> + Send + Sync + 'static) {
        self.panels.lock().unwrap().push(Box::new(is_taken));
    }

    fn taken(&self) -> usize {
        let panels = self.panels.lock().unwrap();
        panels.iter().filter(|taken| taken() == Some(true)).count()
    }

    fn look(&self) {
        let taken = self.taken();
        self.changing.lock().unwrap().push(taken);
    }

    pub(crate) fn told(&self) {
        let taken = self.taken();
        self.telling.lock().unwrap().push(taken);
    }

    /// Forgets what was seen so far.
    pub(crate) fn close(&self) {
        self.changing.lock().unwrap().clear();
        self.telling.lock().unwrap().clear();
    }

    /// The most panels there were taken as one was told, if any was.
    pub(crate) fn most_taken_as_one_was_told(&self) -> Option<usize> {
        self.telling.lock().unwrap().iter().copied().max()
    }

    /// Two panels were never taken at once, and none as one was told; and this
    /// saw at least one of them change.
    pub(crate) fn assert_one_at_a_time(&self, what: &str) {
        let changing = self.changing.lock().unwrap();
        assert!(!changing.is_empty(), "{what}: nothing was seen to change");
        let two = changing.iter().find(|taken| **taken != 1);
        assert_eq!(two, None, "{what}: so many panels were taken at once");
        let telling = self.telling.lock().unwrap();
        let held = telling.iter().find(|taken| **taken != 0);
        assert_eq!(held, None, "{what}: so many were taken as one was told");
    }
}

/// Every launcher is shown, and whoever asks is looked at.
impl Launchers for Eyes {
    fn shows(&self, _name: &LauncherName) -> bool {
        self.look();
        true
    }

    fn names(&self) -> Vec<LauncherName> {
        Vec::new()
    }

    fn launch(&self, name: &LauncherName) -> Result<(), LaunchError> {
        Err(LaunchError::NotShown(name.clone()))
    }
}

/// A background that writes down what it is asked, and looks at who asks.
struct Seen {
    eyes: Arc<Eyes>,
    inside: Arc<RecordingBackground>,
}

impl Background for Seen {
    fn start(&self, id: ComponentId, job: LoopJob) {
        self.inside.start(id, job);
    }

    fn stop(&self, id: &ComponentId) {
        self.eyes.look();
        self.inside.stop(id);
    }

    fn stop_all(&self) {
        self.inside.stop_all();
    }
}

/// A device of the test: the template chosen for it, whether it follows the
/// applications, and how large its panel is.
#[derive(Clone, Copy)]
pub(crate) struct Has<'a> {
    pub template: &'a str,
    pub follows_apps: bool,
    pub size: PanelSize,
}

/// One with the template `key` that stays with it, as large as the panel of this
/// computer.
pub(crate) fn has(key: &str) -> Has<'_> {
    Has {
        template: key,
        follows_apps: false,
        size: PANEL_SIZE,
    }
}

/// The same, but it follows the applications.
pub(crate) fn follows(key: &str) -> Has<'_> {
    Has {
        follows_apps: true,
        ..has(key)
    }
}

pub(crate) fn id(n: u8) -> DeviceId {
    DeviceId::new(&format!("{n:032x}")).expect("a device id")
}

/// What each panel was told, by the number of its device: 0 is this computer.
pub(crate) type Told = Arc<Mutex<Vec<(u8, Changed)>>>;

/// Some devices, from number 1 on, that are paired; those with a panel are
/// connected.
pub(crate) struct Paired {
    pub hub: Arc<KeyHub<Sender>>,
    pub store: Arc<InMemoryDevices>,
    pub kept: KeptDevices,
    pub panels: Panels,
    pub eyes: Arc<Eyes>,
    pub told: Told,
    backgrounds: Vec<Arc<RecordingBackground>>,
}

impl Paired {
    /// Each of `all` with its template on its panel, as it was left.
    pub(crate) fn new(folders: &TemplateFolders, all: &[Has<'_>]) -> Self {
        let device = |(n, has): (usize, &Has<'_>)| Device {
            id: id(n as u8 + 1),
            name: format!("Device {}", n + 1),
            model: String::new(),
            os: String::new(),
            token_hash: [n as u8; 32],
            paired_at: 1,
            last_seen: 1,
            prefs: DevicePrefs {
                template: Some(has.template.to_string()),
                follows_apps: has.follows_apps,
                sidebar_side: SidebarSide::Right,
                upright_bar: UprightBar::Top,
                layout: Layout::Fill,
                key_size: KeySize::Small,
                motion: Motion::System,
            },
        };
        let store = Arc::new(InMemoryDevices::new(Devices {
            on: true,
            port: 47821,
            pc_id: "00".into(),
            public_networks: false,
            paired: all.iter().enumerate().map(device).collect(),
        }));
        let mut paired = Self {
            hub: KeyHub::new(Outputs::default().sender()),
            kept: KeptDevices::new(Arc::clone(&store) as Arc<dyn DeviceStore>),
            store,
            panels: Panels::default(),
            eyes: Arc::default(),
            told: Told::default(),
            backgrounds: Vec::new(),
        };
        for (n, has) in all.iter().enumerate() {
            paired.connect(folders, n as u8 + 1, has);
        }
        paired.eyes.close();
        paired
    }

    fn connect(&mut self, folders: &TemplateFolders, n: u8, has: &Has<'_>) {
        let store = Arc::clone(&self.store) as Arc<dyn DeviceStore>;
        let config = DeviceConfig::new(id(n), store, Arc::clone(&self.kept.turn));
        let sender = self.hub.sender(PanelId::Device(id(n)));
        let mut panel = app_panel(folders, has.template, sender, Box::new(config), has.size);
        let background = self.look_at(&mut panel);
        self.backgrounds.push(background);
        let (told, eyes) = (Arc::clone(&self.told), Arc::clone(&self.eyes));
        let device = Arc::new(DevicePanel {
            id: id(n),
            background: panel.background(),
            panel: Mutex::new(panel),
            gate: PressGate::new(),
            changed: Box::new(move |what| {
                eyes.told();
                told.lock().unwrap().push((n, what));
            }),
        });
        self.eyes.watch_device(&device);
        self.panels.insert(device);
    }

    /// Gives `panel` the launchers and the background that look at who asks.
    pub(crate) fn look_at(&self, panel: &mut AppPanel) -> Arc<RecordingBackground> {
        let inside = Arc::new(RecordingBackground::new());
        panel.set_background(Arc::new(Seen {
            eyes: Arc::clone(&self.eyes),
            inside: Arc::clone(&inside),
        }));
        panel.set_launchers(Arc::clone(&self.eyes) as Arc<dyn Launchers>);
        inside
    }

    pub(crate) fn device(&self, n: u8) -> Arc<DevicePanel> {
        self.panels.get(&id(n)).expect("it is connected")
    }

    /// Starts the loop of `farm` on the device `n`.
    pub(crate) fn farm(&self, n: u8) {
        farm(&self.device(n).panel);
    }

    /// The buttons whose loop was told to stop on the device `n`.
    pub(crate) fn stopped(&self, n: u8) -> usize {
        self.backgrounds[usize::from(n) - 1].stopped().len()
    }

    pub(crate) fn shown(&self, n: u8) -> Option<String> {
        name_on(&self.device(n).panel)
    }

    /// The template kept for the device `n`, connected or not.
    pub(crate) fn chosen(&self, n: u8) -> Option<String> {
        let kept = self.store.kept().paired;
        let device = kept.iter().find(|device| device.id == id(n));
        device.expect("it is paired").prefs.template.clone()
    }

    /// What was told since the last time, in the order of the panels.
    pub(crate) fn told(&self) -> Vec<(u8, Changed)> {
        std::mem::take(&mut self.told.lock().unwrap())
    }
}

/// A panel as the application makes it, with the template `key` on it.
pub(crate) fn app_panel(
    folders: &TemplateFolders,
    key: &str,
    sender: HubSender<Sender>,
    config: Box<dyn ConfigStore + Send>,
    size: PanelSize,
) -> AppPanel {
    Panel::new(
        &folders.read(key).expect("the template is there"),
        StaticKeybindProvider::demo(),
        sender,
        SystemClock::new(),
        config,
        size,
    )
    .expect("the template loads")
    .named(Some(key.to_string()))
}

pub(crate) fn farm(panel: &Mutex<AppPanel>) {
    let mut panel = panel.lock().unwrap();
    let seen = panel.render().view.key;
    panel.press("farm", &seen, false, Gesture::Tap).unwrap();
}

pub(crate) fn is_running(panel: &Mutex<AppPanel>) -> bool {
    let view = panel.lock().unwrap().render().view;
    view.page.components.iter().any(|c| c.active.is_some())
}

pub(crate) fn name_on(panel: &Mutex<AppPanel>) -> Option<String> {
    panel.lock().unwrap().template_name().map(str::to_string)
}

pub(crate) fn next_page(panel: &Mutex<AppPanel>) {
    let mut panel = panel.lock().unwrap();
    panel.answer_navigate(&NavIntentDto::NextPage).unwrap();
}

/// The page on screen, and the labels it has.
pub(crate) fn page_of(panel: &Mutex<AppPanel>) -> (usize, Vec<String>) {
    let view = panel.lock().unwrap().render().view;
    let labels = view.page.components.iter().filter_map(|c| c.label.clone());
    (view.location.page_index, labels.collect())
}
