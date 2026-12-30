//! The panels of the devices. The one of this computer is apart, the
//! `Mutex<AppPanel>` Tauri manages; what goes over them all is
//! [`Panels::each`].

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, TryLockError};

use plinth_application::{Background, DeviceId};
use tauri::Emitter;

use crate::commands::{AppPanel, PANEL_CHANGED_EVENT};
use crate::press_gate::PressGate;
use crate::readings::READINGS_CHANGED_EVENT;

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
pub fn tell_screen(app: &tauri::AppHandle, what: Changed) {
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

    use plinth_application::testing::{FakeReadings, InMemoryConfigStore, RecordingBackground};
    use plinth_application::{HubSender, KeyHub, NoBackground, PanelId, SystemReadings};
    use plinth_domain::{ComponentId, Gesture};
    use plinth_infra::clock::SystemClock;
    use plinth_infra::keybinds_static::StaticKeybindProvider;
    use plinth_infra::template_dir::TemplatePackage;

    use crate::commands::{Outputs, Sender};
    use crate::panel::{Panel, PANEL_SIZE};
    use crate::readings::{read_all, RoundReadings};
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
}
