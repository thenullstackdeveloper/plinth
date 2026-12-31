//! The panels of the devices. The one of this computer is apart, the
//! `Mutex<AppPanel>` Tauri manages; what goes over them all is
//! [`Panels::each`].

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, TryLockError};

use plinth_application::{
    Background, Clock, ConfigStore, DeviceId, DevicePrefs, DeviceStore, GameKeybindProvider,
    InputSender, StoreError,
};
use tauri::Emitter;

use crate::applications::put_wanted;
use crate::commands::{AppPanel, PANEL_CHANGED_EVENT};
use crate::panel::Panel;
use crate::press_gate::PressGate;
use crate::readings::READINGS_CHANGED_EVENT;
use crate::templates::{TemplateFolders, DEFAULT_TEMPLATE_KEY};

/// What a panel is told that changed in it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Changed {
    View,
    Readings,
    Template,
    Language,
    Stopped,
}

impl Changed {
    /// The event that tells it to the panel of this computer, whose page then
    /// asks for the view again.
    fn event(self) -> &'static str {
        match self {
            Self::Readings => READINGS_CHANGED_EVENT,
            Self::View | Self::Template | Self::Language | Self::Stopped => PANEL_CHANGED_EVENT,
        }
    }
}

/// Tells the panel of this computer that `what` changed in it.
pub fn tell_screen<R: tauri::Runtime>(app: &tauri::AppHandle<R>, what: Changed) {
    if let Err(e) = app.emit(what.event(), ()) {
        eprintln!("plinth: could not tell the panel what changed ({what:?}): {e}");
    }
}

/// The panel of a device, with what is its own: its gate and its loops.
pub struct DevicePanel {
    pub id: DeviceId,
    pub panel: Mutex<AppPanel>,
    pub gate: PressGate,
    pub background: Arc<dyn Background>,
    pub changed: Box<dyn Fn(Changed) + Send + Sync>,
}

impl DevicePanel {
    /// Its panel, also one a panicked thread left behind.
    pub(crate) fn lock(&self) -> MutexGuard<'_, AppPanel> {
        self.panel.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Changes its panel with `change`, and once it is let go tells it `what`, if
    /// `change` says that something changed.
    pub(crate) fn change(&self, what: Changed, change: impl FnOnce(&mut AppPanel) -> bool) {
        // Let go before it is told.
        let changed = change(&mut self.lock());
        if changed {
            (self.changed)(what);
        }
    }
}

/// Where what is chosen for each device is kept, and the turn of whoever changes
/// it: the panels of the devices have both too.
pub struct KeptDevices {
    pub store: Arc<dyn DeviceStore>,
    pub turn: Arc<Mutex<()>>,
}

impl KeptDevices {
    pub fn new(store: Arc<dyn DeviceStore>) -> Self {
        Self {
            store,
            turn: Arc::default(),
        }
    }

    /// Gives the template `to` to every device that has `from`, connected or not,
    /// and keeps it. The panels of those that are connected are told apart.
    pub fn rename_template(&self, from: Option<&str>, to: &str) -> Result<(), StoreError> {
        let _turn = self.turn.lock().unwrap_or_else(PoisonError::into_inner);
        let mut all = self.store.load()?;
        let mut is_changed = false;
        for device in &mut all.paired {
            let template = &mut device.prefs.template;
            if is_same_choice(template.as_deref(), from) {
                *template = Some(to.to_string());
                is_changed = true;
            }
        }
        if is_changed {
            self.store.save(&all)?;
        }
        Ok(())
    }
}

/// Whether the device with the template `chosen` has `key`: with none chosen it has
/// the one Plinth starts with.
pub(crate) fn is_same_choice(chosen: Option<&str>, key: Option<&str>) -> bool {
    chosen.unwrap_or(DEFAULT_TEMPLATE_KEY) == key.unwrap_or(DEFAULT_TEMPLATE_KEY)
}

/// Puts on the `panel` of a device that follows the applications the template of
/// the one in use, `owner`, or, without one, the one in its `prefs`, on the page
/// it was left on. One that does not load or fit leaves its own. One that is
/// locked, or does not follow them, stays as it is. Returns whether the template
/// on it changed; nothing is saved.
pub fn settle_device<I, P, C, S>(
    folders: &TemplateFolders,
    owner: Option<&str>,
    prefs: &DevicePrefs,
    panel: &mut Panel<I, P, C, S>,
) -> bool
where
    I: InputSender,
    P: GameKeybindProvider,
    C: Clock,
    S: ConfigStore,
{
    prefs.follows_apps && put_wanted(folders, owner, prefs.template.as_deref(), panel)
}

/// The panels of the devices, by their id.
#[derive(Default)]
pub struct Panels(Mutex<BTreeMap<DeviceId, Arc<DevicePanel>>>);

impl Panels {
    fn map(&self) -> MutexGuard<'_, BTreeMap<DeviceId, Arc<DevicePanel>>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Takes `panel` in, in place of the one its device had.
    pub fn insert(&self, panel: Arc<DevicePanel>) {
        // The one before is dropped with the map let go.
        let _before = self.map().insert(panel.id.clone(), panel);
    }

    pub fn remove(&self, id: &DeviceId) -> Option<Arc<DevicePanel>> {
        self.map().remove(id)
    }

    pub fn get(&self, id: &DeviceId) -> Option<Arc<DevicePanel>> {
        self.map().get(id).cloned()
    }

    /// Those there are now: a copy, with the map let go.
    pub fn all(&self) -> Vec<Arc<DevicePanel>> {
        self.map().values().cloned().collect()
    }

    /// Those with the template `key` on screen.
    pub fn showing(&self, key: Option<&str>) -> Vec<Arc<DevicePanel>> {
        let mut all = self.all();
        all.retain(|device| device.lock().template_name() == key);
        all
    }

    /// Calls `f` with every panel and what tells it a change: that of this
    /// computer, `screen`, and those of the devices. It holds none of them, nor
    /// the map.
    pub fn each(
        &self,
        screen: (&Mutex<AppPanel>, &dyn Fn(Changed)),
        mut f: impl FnMut(&Mutex<AppPanel>, &dyn Fn(Changed)),
    ) {
        f(screen.0, screen.1);
        for device in self.all() {
            f(&device.panel, device.changed.as_ref());
        }
    }

    /// Whether to leave `panel` for the next look: a press has it, for up to 3
    /// seconds, and there are others that would wait with it. With no devices
    /// the panel of this computer is always waited for.
    pub fn is_for_later(&self, panel: &Mutex<AppPanel>) -> bool {
        let alone = self.map().is_empty();
        !alone && matches!(panel.try_lock(), Err(TryLockError::WouldBlock))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use std::cell::{Cell, RefCell};

    use std::time::{Duration, Instant};

    use plinth_application::ports::{Layout, Motion};
    use plinth_application::testing::{
        FakeKeyboard, FakeReadings, InMemoryConfigStore, RecordingBackground,
    };
    use plinth_application::{
        AppFollow, AppName, Association, Front, FrontApp, HubSender, KeyHub, NoBackground, PanelId,
        Run, StoreProblem, SystemReadings, STEADY,
    };
    use plinth_domain::{BarShape, ComponentId, Gesture, LanguageTag, MemoryUse, PanelSize, Room};
    use plinth_infra::clock::SystemClock;
    use plinth_infra::keybinds_static::StaticKeybindProvider;
    use plinth_infra::template_dir::{TemplateDir, TemplatePackage};

    use crate::applications::{catch_up, pick_on, settle_all, Picked};
    use crate::commands::{change_language, Outputs, Sender};
    use crate::device_desk::{self, follows, has, Has, Paired, KEEPS_RUNNING, LOCK_IN_TOOLS};
    use crate::device_fit::Fit;
    use crate::panel::{NavIntentDto, PANEL_SIZE};
    use crate::readings::{read_all, RoundReadings};
    use crate::say::{Language, UiLanguage};
    use crate::templates::ten_columns_template;
    use crate::tray::{reload_launchers_in_all, switch_or_explain, UpToDate};
    use crate::{leave_all, look_at_all, Watching};

    const TEMPLATE: &str = r#"schema_version: "1.0"
metadata: { game: "World of Warcraft", version: "1.0", author: "plinth" }
pages:
  - id: main
    components:
      - { id: map, position: { row: 0, col: 0 }, keys: "m", label: "Map" }
sidebar: { default_side: right, components: [] }
"#;

    fn id(n: u8) -> DeviceId {
        DeviceId::new(&format!("{n:032x}")).expect("a device id")
    }

    /// A panel as the application makes it. It sends to the real keyboard, so
    /// nothing here presses anything.
    fn app_panel(sender: HubSender<Sender>) -> Mutex<AppPanel> {
        let panel = Panel::new(
            &TemplatePackage::single_file(TEMPLATE),
            StaticKeybindProvider::demo(),
            sender,
            SystemClock::new(),
            Box::new(InMemoryConfigStore::default()) as _,
            PANEL_SIZE,
        );
        Mutex::new(panel.expect("the template loads"))
    }

    type Told = Arc<Mutex<Vec<(u8, Changed)>>>;

    /// The panel of device `n`, which writes in `told` what it is told.
    fn device(hub: &Arc<KeyHub<Sender>>, n: u8, told: &Told) -> Arc<DevicePanel> {
        let told = Arc::clone(told);
        Arc::new(DevicePanel {
            id: id(n),
            panel: app_panel(hub.sender(PanelId::Device(id(n)))),
            gate: PressGate::new(),
            background: Arc::new(NoBackground),
            changed: Box::new(move |what| told.lock().unwrap().push((n, what))),
        })
    }

    fn hub() -> Arc<KeyHub<Sender>> {
        KeyHub::new(Outputs::default().sender())
    }

    #[test]
    fn a_panel_is_there_until_it_is_removed() {
        let (hub, told, panels) = (hub(), Told::default(), Panels::default());
        let ids = |panels: &Panels| -> Vec<DeviceId> {
            panels.all().iter().map(|panel| panel.id.clone()).collect()
        };
        assert!(panels.all().is_empty());
        assert!(panels.get(&id(1)).is_none());

        let (one, two) = (device(&hub, 1, &told), device(&hub, 2, &told));
        panels.insert(Arc::clone(&two));
        panels.insert(Arc::clone(&one));
        assert_eq!(ids(&panels), [id(1), id(2)]);
        assert!(Arc::ptr_eq(&panels.get(&id(2)).unwrap(), &two));

        // The same device again: the new one, in its place.
        let again = device(&hub, 1, &told);
        panels.insert(Arc::clone(&again));
        assert_eq!(ids(&panels), [id(1), id(2)]);
        assert!(Arc::ptr_eq(&panels.get(&id(1)).unwrap(), &again));

        // Those already asked for stay as they were.
        let before = panels.all();
        assert!(Arc::ptr_eq(&panels.remove(&id(1)).unwrap(), &again));
        assert!(panels.remove(&id(1)).is_none());
        assert_eq!(ids(&panels), [id(2)]);
        assert_eq!(before.len(), 2);
    }

    /// Every panel once, each with what tells it, and none of them held, nor the
    /// map, which another thread may need meanwhile.
    #[test]
    fn each_goes_over_every_panel_and_holds_none() {
        let (hub, told, panels) = (hub(), Told::default(), Panels::default());
        for n in [1, 2] {
            panels.insert(device(&hub, n, &told));
        }
        let screen = app_panel(hub.sender(PanelId::Screen));
        let screen_told = RefCell::new(Vec::new());
        let tell_screen = |what: Changed| screen_told.borrow_mut().push(what);
        let calls = Cell::new(0);

        panels.each((&screen, &tell_screen), |panel, changed| {
            calls.set(calls.get() + 1);
            // This one is free, and so are the others.
            assert!(panel.try_lock().is_ok());
            assert!(screen.try_lock().is_ok());
            for other in [1, 2].iter().filter_map(|n| panels.get(&id(*n))) {
                assert!(other.panel.try_lock().is_ok());
            }
            // What it is told goes to the same one.
            let before = told.lock().unwrap().len();
            changed(Changed::Readings);
            let now = told.lock().unwrap().clone();
            let own = match now.get(before) {
                Some((n, _)) => std::ptr::eq(&panels.get(&id(*n)).unwrap().panel, panel),
                None => std::ptr::eq(&screen, panel),
            };
            assert!(own, "another panel was told");
            // The map is free too, to write in it.
            panels.insert(panels.get(&id(1)).unwrap());
        });

        assert_eq!(calls.get(), 3);
        assert_eq!(*screen_told.borrow(), [Changed::Readings]);
        let mut told = told.lock().unwrap().clone();
        told.sort_by_key(|(n, _)| *n);
        assert_eq!(told, [(1, Changed::Readings), (2, Changed::Readings)]);
    }

    /// `farm` loops F, and `cpu` shows the load.
    const LOOPS: &str = r#"schema_version: "1.0"
metadata: { game: "World of Warcraft", version: "1.0", author: "plinth" }
pages:
  - id: main
    components:
      - { id: farm, position: { row: 0, col: 0 }, loop: { keys: "f", every_ms: 1000 }, label: "Farm" }
      - { id: cpu, position: { row: 0, col: 1 }, label: "{value}", show: { source: system.cpu } }
sidebar: { default_side: right, components: [] }
"#;

    /// Puts `LOOPS` in `panel`, with `farm` running in a background that sends
    /// nothing.
    fn farm(panel: &Mutex<AppPanel>) -> Arc<RecordingBackground> {
        let background = Arc::new(RecordingBackground::new());
        let mut panel = panel.lock().unwrap();
        let loops = TemplatePackage::single_file(LOOPS);
        panel.switch_template("loops.yaml", &loops).unwrap();
        panel.set_background(Arc::clone(&background) as Arc<dyn Background>);
        let seen = panel.render().view.key;
        panel.press("farm", &seen, false, Gesture::Tap).unwrap();
        background
    }

    fn farms(panel: &Mutex<AppPanel>) -> bool {
        let view = panel.lock().unwrap().render().view;
        view.page.components.iter().any(|c| c.active.is_some())
    }

    /// The panel of this computer, those of two devices, and what each is told.
    struct Three {
        hub: Arc<KeyHub<Sender>>,
        screen: Mutex<AppPanel>,
        panels: Panels,
        told: Told,
    }

    impl Three {
        fn new() -> Self {
            let (hub, told, panels) = (hub(), Told::default(), Panels::default());
            for n in [1, 2] {
                panels.insert(device(&hub, n, &told));
            }
            let screen = app_panel(hub.sender(PanelId::Screen));
            Self {
                hub,
                screen,
                panels,
                told,
            }
        }

        /// Calls `f` with the panel of this computer, told as number 0.
        fn with_screen<R>(&self, f: impl FnOnce((&Mutex<AppPanel>, &dyn Fn(Changed))) -> R) -> R {
            f((&self.screen, &|what| {
                self.told.lock().unwrap().push((0, what))
            }))
        }

        fn told(&self) -> Vec<(u8, Changed)> {
            std::mem::take(&mut self.told.lock().unwrap())
        }
    }

    #[test]
    fn the_screen_is_told_its_readings_apart() {
        assert_eq!(Changed::Readings.event(), "panel-readings");
        for what in [
            Changed::View,
            Changed::Template,
            Changed::Language,
            Changed::Stopped,
        ] {
            assert_eq!(what.event(), "panel-changed", "{what:?}");
        }
    }

    #[test]
    fn a_loop_that_failed_is_forgotten_in_its_own_panel() {
        let three = Three::new();
        let one = three.panels.get(&id(1)).unwrap();
        let two = three.panels.get(&id(2)).unwrap();
        for panel in [&three.screen, &one.panel, &two.panel] {
            farm(panel);
        }
        let watching = Watching::new(Arc::new(|| {}));
        let mut fails = [
            PanelId::Screen,
            PanelId::Device(id(1)),
            PanelId::Device(id(2)),
        ]
        .map(|panel| watching.listen(panel))
        .into_iter();
        let look = || three.with_screen(|screen| look_at_all(&watching, screen, &three.panels));
        let failed = ComponentId::new("farm");
        let (screen_fails, one_fails) = (fails.next().unwrap(), fails.next().unwrap());

        assert!(!look());
        assert_eq!(three.told(), []);
        one_fails.send(failed.clone()).unwrap();
        assert!(!look());
        assert_eq!(three.told(), [(1, Changed::Stopped)]);
        assert!(farms(&three.screen) && !farms(&one.panel) && farms(&two.panel));

        // One that a press has is left for later, and what failed with it.
        farm(&one.panel);
        one_fails.send(failed.clone()).unwrap();
        screen_fails.send(failed).unwrap();
        let pressing = one.panel.lock().unwrap();
        assert!(look(), "it looks again");
        assert_eq!(three.told(), [(0, Changed::Stopped)]);
        drop(pressing);
        assert!(!look());
        assert_eq!(three.told(), [(1, Changed::Stopped)]);
        assert!(!farms(&one.panel));
    }

    #[test]
    fn the_end_lets_go_of_every_panel() {
        let three = Three::new();
        let devices = three.panels.all();
        let panels: Vec<&Mutex<AppPanel>> = std::iter::once(&three.screen)
            .chain(devices.iter().map(|device| &device.panel))
            .collect();
        let backgrounds: Vec<_> = panels.iter().map(|panel| farm(panel)).collect();

        leave_all(&three.hub, &three.screen, &three.panels);

        for (panel, background) in panels.iter().zip(&backgrounds) {
            assert!(!farms(panel));
            assert_eq!(background.stopped(), [ComponentId::new("farm")]);
            assert_eq!(background.stops_of_all(), 1);
        }
    }

    #[test]
    fn every_panel_shows_what_was_read_once() {
        let three = Three::new();
        let system = Arc::new(FakeReadings::new());
        let round = Arc::new(RoundReadings::new(
            Arc::clone(&system) as Arc<dyn SystemReadings>
        ));
        let one = three.panels.get(&id(1)).unwrap();
        let two = three.panels.get(&id(2)).unwrap();
        for panel in [&three.screen, &one.panel, &two.panel] {
            farm(panel);
            let readings = Arc::clone(&round) as Arc<dyn SystemReadings>;
            panel.lock().unwrap().set_readings(readings);
        }
        let start = Instant::now();
        let read = |after: u64| {
            let now = start + Duration::from_secs(after);
            three.with_screen(|screen| read_all(&round, screen, &three.panels, now));
        };
        let all = [0, 1, 2].map(|n| (n, Changed::Readings));

        system.set_cpu_load(Ok(Some(40)));
        read(0);
        assert_eq!(three.told(), all);
        assert_eq!(system.cpu_load_calls(), 1);

        // One that a press has does not keep the others from theirs.
        system.set_cpu_load(Ok(Some(70)));
        let pressing = one.panel.lock().unwrap();
        read(10);
        assert_eq!(three.told(), [all[0], all[2]]);
        drop(pressing);
        read(10);
        assert_eq!(three.told(), [all[1]]);
        // And none of them stopped what it runs.
        for panel in [&three.screen, &one.panel, &two.panel] {
            assert!(farms(panel));
        }
    }

    /// Alone, the panel of this computer is waited for, as it always was.
    #[test]
    fn a_panel_is_left_for_later_only_if_others_wait() {
        let (hub, told, panels) = (hub(), Told::default(), Panels::default());
        let screen = app_panel(hub.sender(PanelId::Screen));
        let pressing = screen.lock().unwrap();
        assert!(!panels.is_for_later(&screen));
        panels.insert(device(&hub, 1, &told));
        assert!(panels.is_for_later(&screen));
        drop(pressing);
        assert!(!panels.is_for_later(&screen));
    }

    // --- Each has its template ---

    /// The panel of this computer and those of some devices, over the folders of
    /// the test, with the applications `game.exe` and `chat.exe` in use when it
    /// says.
    struct Desk {
        root: std::path::PathBuf,
        folders: TemplateFolders,
        follow: Mutex<AppFollow>,
        now: Cell<Instant>,
        screen: Arc<Mutex<AppPanel>>,
        paired: Paired,
    }

    impl Drop for Desk {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.root);
        }
    }

    impl Desk {
        /// `own.yaml`, `game.yaml`, `chat.yaml` and `other.yaml` are the user's, and
        /// the first is on this computer; each of `devices` has its own.
        fn new(test: &str, devices: &[Has<'_>]) -> Self {
            let name = format!("plinth-panels-{test}-{}", std::process::id());
            let root = std::env::temp_dir().join(name);
            let _ = std::fs::remove_dir_all(&root);
            std::fs::create_dir_all(root.join("builtin")).unwrap();
            std::fs::create_dir_all(root.join("user")).unwrap();
            for name in ["own", "game", "chat", "other"] {
                let file = root.join(format!("user/{name}.yaml"));
                std::fs::write(file, KEEPS_RUNNING).unwrap();
            }
            let folders = TemplateFolders {
                builtin: TemplateDir::new(root.join("builtin")),
                user: TemplateDir::new(root.join("user")),
            };
            let paired = Paired::new(&folders, devices);
            let mut prefs = InMemoryConfigStore::default().load().unwrap();
            prefs.last_template = Some("own.yaml".into());
            let config = Box::new(InMemoryConfigStore::new(prefs));
            let sender = paired.hub.sender(PanelId::Screen);
            let mut screen =
                device_desk::app_panel(&folders, "own.yaml", sender, config, PANEL_SIZE);
            paired.look_at(&mut screen);
            let screen = Arc::new(Mutex::new(screen));
            paired.eyes.watch(&screen);
            paired.eyes.close();
            let of = |program: &str, template: &str| Association {
                app: AppName::new(program).unwrap(),
                label: program.into(),
                template: template.into(),
            };
            let all = vec![of("game.exe", "game.yaml"), of("chat.exe", "chat.yaml")];
            Self {
                root,
                folders,
                follow: Mutex::new(AppFollow::new(all)),
                now: Cell::new(Instant::now()),
                screen,
                paired,
            }
        }

        /// The program `name` rules, or the desktop, and every panel is put up to
        /// date, as the thread that looks at what is in front does.
        fn go_to(&self, name: Option<&str>) {
            let front = name.map_or(Front::Desktop, |name| {
                Front::App(FrontApp {
                    name: AppName::new(name).unwrap(),
                    run: Run {
                        pid: name.bytes().map(u32::from).sum(),
                        started: 7,
                    },
                })
            });
            {
                let mut follow = self.follow.lock().unwrap();
                follow.see(front.clone(), true, self.now.get());
                self.now.set(self.now.get() + STEADY);
                assert!(follow.see(front, true, self.now.get()), "{name:?} rules");
            }
            self.settle();
        }

        fn settle(&self) {
            let tell = |what| self.tell_screen(what);
            settle_all(
                &self.folders,
                &self.follow,
                (&self.screen, &tell),
                &self.paired.panels,
                &self.paired.kept,
            );
        }

        fn tell_screen(&self, what: Changed) {
            self.paired.eyes.told();
            assert!(self.follow.try_lock().is_ok(), "it holds what is followed");
            self.paired.told.lock().unwrap().push((0, what));
        }

        /// The templates on this computer and on the devices, in their order.
        fn shown(&self) -> Vec<String> {
            let screen = device_desk::name_on(&self.screen);
            let devices = self.paired.panels.all();
            let devices = devices.iter().map(|one| device_desk::name_on(&one.panel));
            let all = std::iter::once(screen).chain(devices);
            all.map(|name| name.expect("it has a name")).collect()
        }

        fn change_follows(&self, n: usize, on: bool) {
            let mut all = self.paired.store.kept();
            all.paired[n - 1].prefs.follows_apps = on;
            self.paired.store.save(&all).unwrap();
        }
    }

    #[test]
    fn those_showing_a_template_are_told_by_its_key() {
        let desk = Desk::new(
            "showing",
            &[has("own.yaml"), has("game.yaml"), has("own.yaml")],
        );
        let showing = |key: Option<&str>| -> Vec<DeviceId> {
            let panels = desk.paired.panels.showing(key);
            panels.iter().map(|panel| panel.id.clone()).collect()
        };
        assert_eq!(showing(Some("own.yaml")), [id(1), id(3)]);
        assert_eq!(showing(Some("game.yaml")), [id(2)]);
        assert_eq!(showing(Some("other.yaml")), []);
        assert_eq!(showing(None), []);
    }

    #[test]
    fn a_device_keeps_its_template_in_a_game() {
        let desk = Desk::new("keeps", &[has("other.yaml"), follows("other.yaml")]);
        desk.paired.farm(1);
        for app in [Some("game.exe"), Some("chat.exe"), None] {
            desk.go_to(app);
            assert_eq!(desk.shown()[1], "other.yaml", "{app:?}");
        }
        assert!(device_desk::is_running(&desk.paired.device(1).panel));
        assert_eq!(desk.paired.stopped(1), 0);
        assert!(desk.paired.told().iter().all(|(n, _)| *n != 1));

        // The switch is looked at every time: from now on it does.
        desk.change_follows(1, true);
        desk.change_follows(2, false);
        desk.go_to(Some("game.exe"));
        assert_eq!(desk.shown(), ["game.yaml", "game.yaml", "other.yaml"]);
    }

    /// It lets go of what it ran, is told once, and nothing of it is kept: the
    /// template chosen for it is the same.
    #[test]
    fn one_that_follows_changes_and_comes_back_to_its_page() {
        let desk = Desk::new("follows", &[follows("other.yaml"), follows("game.yaml")]);
        let first = desk.paired.device(1);
        desk.paired.farm(1);
        desk.paired.farm(2);
        device_desk::next_page(&first.panel);

        desk.go_to(Some("game.exe"));
        assert_eq!(desk.shown(), ["game.yaml"; 3]);
        assert_eq!(desk.paired.stopped(1), 1);
        // The other one had it already: it goes on with what it runs.
        assert_eq!(desk.paired.stopped(2), 0);
        assert!(device_desk::is_running(&desk.paired.device(2).panel));
        let told = [(0, Changed::Template), (1, Changed::Template)];
        assert_eq!(desk.paired.told(), told);
        desk.paired.eyes.assert_one_at_a_time("into the game");
        // Nothing new to do.
        desk.settle();
        assert_eq!(desk.paired.told(), []);

        desk.go_to(Some("chat.exe"));
        assert_eq!(desk.shown(), ["chat.yaml"; 3]);
        desk.go_to(None);
        assert_eq!(desk.shown(), ["own.yaml", "other.yaml", "game.yaml"]);
        assert_eq!(device_desk::page_of(&first.panel).0, 1, "where it was");
        assert_eq!(desk.paired.store.saves(), 0);
        desk.paired.eyes.assert_one_at_a_time("out of it");
    }

    #[test]
    fn a_locked_one_does_not_change() {
        let desk = Desk::new("locked", &[follows("other.yaml"), follows("other.yaml")]);
        let lock = || {
            let device = desk.paired.device(1);
            let mut panel = device.panel.lock().unwrap();
            let seen = panel.render().view.key;
            panel.press("lock", &seen, false, Gesture::Tap).unwrap();
        };
        lock();
        desk.go_to(Some("game.exe"));
        assert_eq!(desk.shown(), ["game.yaml", "other.yaml", "game.yaml"]);
        // Unlocked, it has the one there is by then.
        lock();
        desk.settle();
        assert_eq!(desk.shown(), ["game.yaml"; 3]);
        // And locked in the game, it stays in it.
        lock();
        desk.go_to(None);
        assert_eq!(desk.shown(), ["own.yaml", "game.yaml", "other.yaml"]);
    }

    /// Neither does one that does not load, until it is mended and read again.
    #[test]
    fn one_that_does_not_fit_stays_with_its_own() {
        let small = Has {
            size: PanelSize {
                width: 420,
                height: 300,
            },
            ..follows("other.yaml")
        };
        let desk = Desk::new("small", &[small, follows("other.yaml")]);
        let write = |yaml: &str| std::fs::write(desk.root.join("user/chat.yaml"), yaml).unwrap();
        write(&ten_columns_template());
        desk.go_to(Some("chat.exe"));
        assert_eq!(desk.shown(), ["chat.yaml", "other.yaml", "chat.yaml"]);

        // From a game that fits, it is its own that comes, and not that one.
        desk.go_to(Some("game.exe"));
        assert_eq!(desk.shown()[1], "game.yaml");
        desk.paired.told();
        desk.go_to(Some("chat.exe"));
        assert_eq!(desk.shown(), ["chat.yaml", "other.yaml", "chat.yaml"]);
        let told = [0, 1, 2].map(|n| (n, Changed::Template));
        assert_eq!(desk.paired.told(), told);

        desk.go_to(None);
        write("pages: [");
        desk.go_to(Some("chat.exe"));
        assert_eq!(desk.shown(), ["own.yaml", "other.yaml", "other.yaml"]);
        write(KEEPS_RUNNING);
        desk.settle();
        assert_eq!(desk.shown(), ["chat.yaml"; 3]);
    }

    /// Five columns, 368 across, fit the 371 over the row of one held upright, and not
    /// what a sidebar beside the page would leave.
    #[test]
    fn one_held_upright_has_what_fits_over_its_row() {
        let desk = Desk::new("upright", &[follows("other.yaml")]);
        let five = include_str!("../tests/fixtures/templates/fit-small.yaml");
        std::fs::write(desk.root.join("user/chat.yaml"), five).unwrap();
        let device = desk.paired.device(1);
        let upright = Fit {
            room: Room {
                panel: PanelSize {
                    width: 371,
                    height: 824,
                },
                bar: BarShape::Row,
                bar_button: 46,
            },
            scale: 97,
        };
        let turn = |fit: Fit| {
            let other = desk.folders.read("other.yaml").unwrap();
            let mut panel = device.panel.lock().unwrap();
            panel.show_in(fit, Some("other.yaml"), &other).unwrap();
        };
        turn(upright);
        desk.go_to(Some("chat.exe"));
        assert_eq!(desk.shown()[1], "chat.yaml");
        desk.go_to(None);
        assert_eq!(desk.shown()[1], "other.yaml");

        // And so it is with one picked for it.
        let pick = || {
            let mut panel = device.panel.lock().unwrap();
            switch_or_explain(&desk.folders, &mut panel, "chat.yaml")
        };
        assert_eq!(pick(), Ok(()));
        desk.settle();
        turn(Fit {
            room: Room::beside(upright.room.panel),
            scale: 100,
        });
        assert!(pick().is_err());
    }

    /// One save can unlock this panel, with another template waiting for its
    /// display, and a device, with that of an application: each gets its own.
    #[test]
    fn unlocked_at_once_the_screen_and_a_device_catch_up() {
        for waits in [true, false] {
            let desk = Desk::new("catch-up", &[follows("other.yaml")]);
            let device = desk.paired.device(1);
            let turn_the_lock = |panel: &Mutex<AppPanel>| {
                let mut panel = panel.lock().unwrap();
                let seen = panel.render().view.key;
                panel.press("lock", &seen, false, Gesture::Tap).unwrap();
            };
            for panel in [&*desk.screen, &device.panel] {
                turn_the_lock(panel);
            }
            desk.screen.lock().unwrap().set_held_back(waits);
            desk.go_to(Some("game.exe"));
            assert_eq!(desk.shown(), ["own.yaml", "other.yaml"], "locked");
            let followed = Cell::new(0);
            let follow = || {
                followed.set(followed.get() + 1);
                let mut screen = desk.screen.lock().unwrap();
                let chat = desk.folders.read("chat.yaml").unwrap();
                screen
                    .show_for_display(PANEL_SIZE, Some("chat.yaml"), &chat)
                    .unwrap();
            };

            // The screen still locked, nothing of the displays comes.
            turn_the_lock(&device.panel);
            catch_up(&desk.screen, follow, || desk.settle());
            assert_eq!(followed.get(), 0);
            assert_eq!(desk.shown(), ["own.yaml", "game.yaml"]);

            let mine = desk.folders.read("other.yaml").unwrap();
            device
                .panel
                .lock()
                .unwrap()
                .show_for_app(Some("other.yaml"), &mine)
                .unwrap();
            turn_the_lock(&desk.screen);
            catch_up(&desk.screen, follow, || desk.settle());
            assert_eq!(followed.get(), usize::from(waits));
            assert_eq!(desk.shown(), ["game.yaml", "game.yaml"], "{waits}");
        }
    }

    /// `Reload templates` with other launchers can leave a locked panel without its
    /// lock, this one and that of a device: what waited comes then, and one that
    /// still has it stays as it was.
    #[test]
    fn a_panel_the_launchers_unlock_catches_up() {
        for waits in [false, true] {
            let desk = Desk::new("reload", &[follows("own.yaml"), follows("other.yaml")]);
            let devices = [1, 2].map(|n| desk.paired.device(n));
            let panels = [&*desk.screen, &devices[0].panel, &devices[1].panel];
            let tools = TemplatePackage::single_file(LOCK_IN_TOOLS);
            for (n, panel) in panels.into_iter().enumerate() {
                let mut panel = panel.lock().unwrap();
                let press = |panel: &mut AppPanel, id: &str| {
                    let seen = panel.render().view.key;
                    panel.press(id, &seen, false, Gesture::Tap).unwrap();
                };
                if n < 2 {
                    panel.put_edited(&tools).unwrap();
                    press(&mut panel, "tools");
                }
                press(&mut panel, "lock");
            }
            desk.screen.lock().unwrap().set_held_back(waits);
            desk.go_to(Some("game.exe"));
            assert_eq!(desk.shown(), ["own.yaml", "own.yaml", "other.yaml"]);
            desk.paired.told();

            let tell = |what| desk.tell_screen(what);
            // Without a file, the ones of Plinth: `notes` is none of them.
            let none = desk.root.join("launchers.json");
            let outputs = Outputs::default();
            // With none held: whoever is told may ask any of them.
            let locked = || panels.map(|panel| panel.try_lock().unwrap().is_locked());
            let seen = RefCell::new(Vec::new());
            let see = |who| seen.borrow_mut().push((who, locked()));
            let followed = Cell::new(false);
            reload_launchers_in_all(
                (&desk.screen, &tell),
                &desk.paired.panels,
                Some(&none),
                &outputs,
                UpToDate {
                    tray: &|| see("tray"),
                    settings: &|| see("settings"),
                    waiting: &|| {
                        see("waiting");
                        assert_eq!(
                            desk.paired.told(),
                            [0, 1, 2].map(|n| (n, Changed::View)),
                            "each shows its lock as it is now"
                        );
                        catch_up(&desk.screen, || followed.set(true), || desk.settle());
                    },
                },
            );
            let all = ["tray", "settings", "waiting"];
            assert_eq!(seen.take(), all.map(|who| (who, [false, false, true])));
            assert_eq!(followed.get(), waits);
            assert_eq!(desk.shown(), ["game.yaml", "game.yaml", "other.yaml"]);
            assert_eq!(locked(), [false, false, true]);
        }
    }

    /// One that went, locked, to a page with no way back is unlocked as it shows
    /// itself again in another language: what waited comes then too.
    #[test]
    fn a_panel_the_language_unlocks_catches_up() {
        // The way back works only unlocked.
        let trap = LOCK_IN_TOOLS
            .replace("app.go_to_page:apps", "app.go_to_page:main")
            .replace(r#"label: "Map""#, r#"label: { en: "Map", es: "Mapa" }"#);
        for (screen_is_stuck, device_is_stuck) in [(true, false), (false, true), (false, false)] {
            let desk = Desk::new("language-lock", &[follows("own.yaml")]);
            let device = desk.paired.device(1);
            let panels = [&*desk.screen, &device.panel];
            for (panel, is_stuck) in panels.into_iter().zip([screen_is_stuck, device_is_stuck]) {
                let mut panel = panel.lock().unwrap();
                panel
                    .put_edited(&TemplatePackage::single_file(&trap))
                    .unwrap();
                let presses: &[&str] = match is_stuck {
                    true => &["tools", "lock", "out"],
                    false => &["tools", "lock"],
                };
                for id in presses {
                    let seen = panel.render().view.key;
                    panel.press(id, &seen, false, Gesture::Tap).unwrap();
                }
                assert!(panel.is_locked());
            }
            desk.go_to(Some("game.exe"));
            assert_eq!(desk.shown(), ["own.yaml", "own.yaml"]);

            let caught_up = Cell::new(false);
            let language = in_english();
            let catch_up = || {
                caught_up.set(true);
                desk.settle();
            };
            change_language(
                &desk.screen,
                &desk.paired.panels,
                &language,
                Some("es"),
                catch_up,
            )
            .unwrap();

            assert_eq!(caught_up.get(), screen_is_stuck || device_is_stuck);
            let shown = [screen_is_stuck, device_is_stuck].map(|is_stuck| match is_stuck {
                true => "game.yaml",
                false => "own.yaml",
            });
            assert_eq!(desk.shown(), shown);
        }
    }

    /// Taken off this computer, its panel follows nothing, and the devices do.
    #[test]
    fn the_devices_follow_with_no_panel_on_this_computer() {
        let desk = Desk::new("off", &[follows("other.yaml"), has("other.yaml")]);
        desk.screen.lock().unwrap().set_on_screen(false);
        desk.go_to(Some("game.exe"));
        assert_eq!(desk.shown(), ["own.yaml", "game.yaml", "other.yaml"]);
        assert_eq!(desk.paired.told(), [(1, Changed::Template)]);
        desk.go_to(None);
        assert_eq!(desk.shown(), ["own.yaml", "other.yaml", "other.yaml"]);
    }

    /// What the tray and Plinth settings do with the template `key`.
    fn pick(desk: &Desk, key: &str) -> Picked {
        let mut follow = desk.follow.lock().unwrap();
        let mut screen = desk.screen.lock().unwrap();
        pick_on(&desk.folders, &mut follow, &mut screen, key).unwrap()
    }

    #[test]
    fn the_tray_changes_only_the_screen() {
        let desk = Desk::new("tray", &[has("own.yaml"), follows("own.yaml")]);
        assert_eq!(pick(&desk, "other.yaml"), Picked::Put);
        desk.settle();
        assert_eq!(desk.shown(), ["other.yaml", "own.yaml", "own.yaml"]);
        let chosen = [1, 2].map(|n| desk.paired.chosen(n).unwrap());
        assert_eq!(chosen, ["own.yaml", "own.yaml"]);
        assert_eq!(desk.paired.told(), []);
    }

    /// What is answered there is for that panel: the devices have the template of
    /// the application, and not the one kept by hand.
    #[test]
    fn only_the_screen_asks() {
        let desk = Desk::new("asks", &[follows("own.yaml"), has("own.yaml")]);
        desk.go_to(Some("game.exe"));
        // With its own already on a device it is asked, and waits, all the same.
        assert_eq!(pick(&desk, "other.yaml"), Picked::Asked);
        desk.paired.told();
        desk.settle();
        let asked = desk.follow.lock().unwrap().question().cloned();
        let asked = asked.expect("it is still asked");
        assert_eq!(desk.shown(), ["game.yaml", "game.yaml", "own.yaml"]);
        assert_eq!(desk.paired.told(), []);

        assert!(desk.follow.lock().unwrap().answer(asked.id, true));
        desk.settle();
        assert_eq!(desk.shown(), ["other.yaml", "game.yaml", "own.yaml"]);
        assert_eq!(desk.paired.told(), [(0, Changed::Template)]);
        // One that comes to follow now has that of the application too.
        desk.change_follows(2, true);
        desk.settle();
        assert_eq!(desk.shown(), ["other.yaml", "game.yaml", "game.yaml"]);
        assert_eq!(desk.follow.lock().unwrap().question(), None);
    }

    /// Without what was chosen for them nobody knows which ones follow: they stay
    /// as they are, and the panel of this computer goes on.
    #[test]
    fn devices_that_cannot_be_read_stop_nothing() {
        let desk = Desk::new("unread", &[follows("other.yaml")]);
        let problem = StoreProblem::NotValid("expected value".into());
        desk.paired.store.set_broken(Some(problem));
        desk.go_to(Some("game.exe"));
        assert_eq!(desk.shown(), ["game.yaml", "other.yaml"]);
        desk.paired.store.set_broken(None);
        desk.settle();
        assert_eq!(desk.shown(), ["game.yaml"; 2]);
    }

    /// A device in the middle of a long press is waited for with nothing else in
    /// hand: the panel of this computer has changed, and answers.
    #[test]
    fn a_device_that_is_busy_holds_nobody_else() {
        let desk = Desk::new("busy", &[follows("other.yaml"), follows("other.yaml")]);
        let (first, second) = (desk.paired.device(1), desk.paired.device(2));
        {
            let mut follow = desk.follow.lock().unwrap();
            let run = Run { pid: 7, started: 7 };
            let name = AppName::new("game.exe").unwrap();
            let front = Front::App(FrontApp { name, run });
            follow.see(front.clone(), true, desk.now.get());
            assert!(follow.see(front, true, desk.now.get() + STEADY));
        }
        let (say, told) = std::sync::mpsc::channel();
        let (screen, follow) = (&*desk.screen, &desk.follow);
        let (folders, paired) = (&desk.folders, &desk.paired);
        std::thread::scope(|scope| {
            let pressing = first.panel.lock().unwrap();
            let settles = scope.spawn(move || {
                let tell = |what| say.send(what).unwrap();
                settle_all(
                    folders,
                    follow,
                    (screen, &tell),
                    &paired.panels,
                    &paired.kept,
                );
            });
            let heard = told.recv_timeout(FakeKeyboard::PATIENCE);
            // It waits for the first one from here on, or is about to.
            let free = |what: &str, is_free: &dyn Fn() -> bool| {
                let limit = Instant::now() + FakeKeyboard::PATIENCE;
                while !is_free() {
                    assert!(Instant::now() < limit, "{what} is held");
                    std::thread::yield_now();
                }
            };
            free("what is followed", &|| follow.try_lock().is_ok());
            free("this computer", &|| screen.try_lock().is_ok());
            free("the second", &|| second.panel.try_lock().is_ok());
            free("the turn", &|| paired.kept.turn.try_lock().is_ok());
            drop(pressing);
            settles.join().unwrap();
            assert_eq!(heard, Ok(Changed::Template));
        });
        assert_eq!(desk.shown(), ["game.yaml"; 3]);
    }

    /// The panel of a device keeps its choices with it, and its bar is not changed
    /// for choosing something else.
    #[test]
    fn what_is_chosen_on_a_device_is_of_that_device() {
        let desk = Desk::new("chosen", &[has("other.yaml"), has("other.yaml")]);
        let mut expected = desk.paired.store.kept();
        let device = desk.paired.device(1);
        let mut panel = device.panel.lock().unwrap();
        assert_eq!(panel.motion(), Motion::System);
        panel.set_layout(Layout::FixedKeys);
        expected.paired[0].prefs.layout = Layout::FixedKeys;
        assert_eq!(desk.paired.store.kept(), expected);
        let own = desk.folders.read("own.yaml").unwrap();
        panel.switch_template("own.yaml", &own).unwrap();
        expected.paired[0].prefs.template = Some("own.yaml".into());
        assert_eq!(desk.paired.store.kept(), expected);
    }

    // --- What is of every panel ---

    fn in_english() -> Mutex<Language> {
        Mutex::new(Language {
            system: vec![LanguageTag::parse("en-US").unwrap()],
            chosen: None,
            offered: vec![UiLanguage::English, UiLanguage::Spanish],
        })
    }

    /// Each on its page, with its lock and what it runs, and nothing kept for it:
    /// the language is one, that of Plinth.
    #[test]
    fn another_language_reaches_all_and_stops_nothing() {
        let desk = Desk::new("language", &[has("other.yaml"), has("game.yaml")]);
        let language = in_english();
        let devices = [desk.paired.device(1), desk.paired.device(2)];
        for device in &devices {
            device_desk::farm(&device.panel);
            device_desk::next_page(&device.panel);
        }
        let kept = desk.paired.store.kept();
        desk.paired.eyes.close();
        let change =
            |tag| change_language(&desk.screen, &desk.paired.panels, &language, tag, || {});
        let labels = || {
            devices
                .each_ref()
                .map(|one| device_desk::page_of(&one.panel))
        };
        let on_second = |label: &str| (1, vec![label.to_string()]);
        let told = [(1, Changed::Language), (2, Changed::Language)];

        change(Some("es")).unwrap();
        assert_eq!(labels(), [on_second("Mapa"), on_second("Mapa")]);
        assert_eq!(desk.paired.told(), told);
        desk.paired.eyes.assert_one_at_a_time("another language");

        // One that is refused changes nobody.
        assert!(change(Some("xx")).is_err());
        assert_eq!(labels(), [on_second("Mapa"), on_second("Mapa")]);
        assert_eq!(desk.paired.told(), []);

        // One picked on them later speaks it too.
        let mut panel = devices[0].panel.lock().unwrap();
        let chat = desk.folders.read("chat.yaml").unwrap();
        panel.show_for_app(Some("chat.yaml"), &chat).unwrap();
        drop(panel);
        device_desk::next_page(&devices[0].panel);
        assert_eq!(labels()[0], on_second("Mapa"));

        change(None).unwrap();
        assert_eq!(labels(), [on_second("Map"), on_second("Map")]);
        // The second one still runs its loop.
        let intent = NavIntentDto::PrevPage;
        devices[1]
            .panel
            .lock()
            .unwrap()
            .answer_navigate(&intent)
            .unwrap();
        assert!(device_desk::is_running(&devices[1].panel));
        assert_eq!(desk.paired.stopped(2), 0);
        assert_eq!(desk.paired.store.kept(), kept);
    }

    /// A template that says no language writes its numbers as Plinth does, on a
    /// device too.
    #[test]
    fn the_numbers_of_a_device_are_in_the_language_of_plinth() {
        let desk = Desk::new("numbers", &[has("other.yaml")]);
        let device = desk.paired.device(1);
        let system = FakeReadings::new();
        system.set_memory(Some(MemoryUse {
            total_bytes: 32 << 30,
            available_bytes: 8 << 30,
        }));
        {
            let mut panel = device.panel.lock().unwrap();
            let yaml = LOOPS.replace("system.cpu", "system.memory, params: { unit: gb }");
            let memory = TemplatePackage::single_file(&yaml);
            panel.switch_template("memory.yaml", &memory).unwrap();
            panel.set_readings(Arc::new(system));
            assert!(panel.read_due(Instant::now()));
        }
        let language = in_english();
        let change =
            |tag| change_language(&desk.screen, &desk.paired.panels, &language, tag, || {});
        let shown = || device_desk::page_of(&device.panel).1.pop();
        change(Some("es")).unwrap();
        assert_eq!(shown().as_deref(), Some("24,0"));
        change(None).unwrap();
        assert_eq!(shown().as_deref(), Some("24.0"));
    }

    /// `notes` comes and goes on every page with the file, also with the panel off
    /// this computer; what runs goes on.
    #[test]
    fn the_launchers_reach_every_panel() {
        for off in [false, true] {
            let desk = Desk::new("launchers", &[has("other.yaml"), has("own.yaml")]);
            desk.screen.lock().unwrap().set_on_screen(!off);
            desk.paired.farm(1);
            let path = desk.root.join("launchers.json");
            let reload = || {
                let tell = |what| desk.tell_screen(what);
                let screen: (&Mutex<AppPanel>, &dyn Fn(Changed)) = (&desk.screen, &tell);
                let outputs = Outputs::default();
                let nothing = UpToDate {
                    tray: &|| {},
                    settings: &|| {},
                    waiting: &|| {},
                };
                let panels = &desk.paired.panels;
                reload_launchers_in_all(screen, panels, Some(&path), &outputs, nothing)
            };
            let labels = || {
                let devices = [1, 2].map(|n| desk.paired.device(n));
                let [one, two] = devices
                    .each_ref()
                    .map(|one| device_desk::page_of(&one.panel).1);
                [device_desk::page_of(&desk.screen).1, one, two]
            };
            let all = [0, 1, 2].map(|n| (n, Changed::View));

            // Without a file, the ones of Plinth: `notes` is none of them.
            assert_eq!(reload(), None);
            assert_eq!(labels(), [["Farm"]; 3], "{off}");
            assert_eq!(desk.paired.told(), all, "{off}");
            assert_eq!(reload(), None);
            assert_eq!(desk.paired.told(), [], "nothing changed");

            let notes = r#"{ "launchers": [ { "name": "notes", "target": "notepad.exe" } ] }"#;
            std::fs::write(&path, notes).unwrap();
            assert_eq!(reload(), None);
            assert_eq!(labels(), [["Farm", "Notes"]; 3], "{off}");
            assert_eq!(desk.paired.told(), all, "{off}");

            // One that is not valid shows none, on any of them, and says why once.
            std::fs::write(&path, "{").unwrap();
            assert!(reload().is_some());
            assert_eq!(labels(), [["Farm"]; 3], "{off}");
            assert!(device_desk::is_running(&desk.paired.device(1).panel));
            assert_eq!(desk.paired.stopped(1), 0);
            let telling = desk.paired.eyes.most_taken_as_one_was_told();
            assert_eq!(telling, Some(0), "{off}: one was told with a panel taken");
        }
    }
}
