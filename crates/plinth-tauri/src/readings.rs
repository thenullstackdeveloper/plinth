//! When the panel reads what its buttons show: a [`Schedule`] of which
//! button is due, and the thread that reads them and tells the UI when what
//! it shows changed.

use std::collections::BTreeMap;
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

use plinth_application::{Clock, ConfigStore, GameKeybindProvider, InputSender};
use plinth_domain::ComponentId;
use tauri::{Emitter, Manager};

use crate::commands;
use crate::panel::Panel;

/// Event telling the UI the value or the face of a button on screen changed,
/// or how much the pictures move, so it asks for the view again, without its
/// images. Same name in
/// `ui/src/adapters/panelApi.ts`.
pub const READINGS_CHANGED_EVENT: &str = "panel-readings";

/// How often the reading thread looks at which button is due.
pub const READ_EVERY: Duration = Duration::from_millis(100);

/// When each button on screen is read next. A button that comes on screen
/// is due at once; then every its own time, from when it was read.
#[derive(Debug, Default)]
pub struct Schedule {
    next: BTreeMap<ComponentId, Instant>,
}

impl Schedule {
    pub fn new() -> Self {
        Self::default()
    }

    /// The buttons of `visible`, each with how often it is read, that are
    /// due at `now`, in the order of `visible`; each is then due again its
    /// time after `now`. A button not in `visible` is forgotten, so it is
    /// due at once when it comes back.
    pub fn due(&mut self, now: Instant, visible: &[(ComponentId, Duration)]) -> Vec<ComponentId> {
        self.next
            .retain(|id, _| visible.iter().any(|(shown, _)| shown == id));
        let mut due = Vec::new();
        for (id, every) in visible {
            if self.next.get(id).is_some_and(|next| now < *next) {
                continue;
            }
            self.next.insert(id.clone(), now + *every);
            due.push(id.clone());
        }
        due
    }

    /// Forgets every button: each is due at once.
    pub fn clear(&mut self) {
        self.next.clear();
    }
}

/// One look of the reading thread: takes the panel, reads what is due at
/// `now` ([`Panel::read_due`]) and, once the panel is let go, calls `emit`
/// if what a button shows changed. It takes a panel a panicked thread left
/// behind all the same.
pub fn read_once<I, P, C, S>(panel: &Mutex<Panel<I, P, C, S>>, now: Instant, emit: impl Fn())
where
    I: InputSender,
    P: GameKeybindProvider,
    C: Clock,
    S: ConfigStore,
{
    let changed = panel
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .read_due(now);
    if changed {
        emit();
    }
}

/// Starts the thread that reads what the buttons of the managed panel show:
/// every [`READ_EVERY`] it reads the ones due and tells the UI with
/// [`READINGS_CHANGED_EVENT`] when what they show changed. It always looks,
/// with or without a button to read: a look with none due takes the panel
/// for a moment and reads nothing. It never sends a key.
pub fn start_reading(app: &tauri::AppHandle) -> std::io::Result<()> {
    let handle = app.clone();
    std::thread::Builder::new()
        .name("plinth-readings".into())
        .spawn(move || {
            let panel = handle.state::<Mutex<commands::AppPanel>>();
            let emit = || {
                if let Err(e) = handle.emit(READINGS_CHANGED_EVENT, ()) {
                    eprintln!("plinth: could not tell the panel a value changed: {e}");
                }
            };
            loop {
                read_once(&panel, Instant::now(), emit);
                std::thread::sleep(READ_EVERY);
            }
        })?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn id(raw: &str) -> ComponentId {
        ComponentId::new(raw)
    }

    fn ms(n: u64) -> Duration {
        Duration::from_millis(n)
    }

    #[test]
    fn a_new_button_is_due_at_once() {
        let mut schedule = Schedule::new();
        let start = Instant::now();
        let visible = [(id("clock"), ms(1000)), (id("date"), ms(60000))];

        assert_eq!(schedule.due(start, &visible), vec![id("clock"), id("date")]);
        // Read, it is not due again at once.
        assert_eq!(schedule.due(start, &visible), Vec::<ComponentId>::new());
    }

    #[test]
    fn a_button_is_due_every_its_time() {
        let mut schedule = Schedule::new();
        let start = Instant::now();
        let visible = [(id("clock"), ms(1000)), (id("date"), ms(60000))];
        schedule.due(start, &visible);

        assert!(schedule.due(start + ms(999), &visible).is_empty());
        assert_eq!(schedule.due(start + ms(1000), &visible), vec![id("clock")]);
        // Its next time counts from when it was read.
        assert!(schedule.due(start + ms(1999), &visible).is_empty());
        assert_eq!(schedule.due(start + ms(2000), &visible), vec![id("clock")]);
    }

    #[test]
    fn a_button_that_comes_back_is_due_at_once() {
        let mut schedule = Schedule::new();
        let start = Instant::now();
        let both = [(id("clock"), ms(1000)), (id("date"), ms(60000))];
        schedule.due(start, &both);

        // `date` leaves the screen, then comes back.
        schedule.due(start + ms(10), &[(id("clock"), ms(1000))]);
        assert_eq!(schedule.due(start + ms(20), &both), vec![id("date")]);
    }

    #[test]
    fn after_clear_every_button_is_due() {
        let mut schedule = Schedule::new();
        let start = Instant::now();
        let visible = [(id("clock"), ms(1000)), (id("date"), ms(60000))];
        schedule.due(start, &visible);

        schedule.clear();

        assert_eq!(
            schedule.due(start + ms(1), &visible),
            vec![id("clock"), id("date")]
        );
    }

    #[test]
    fn read_once_tells_only_a_change() {
        use std::sync::Arc;

        use plinth_application::testing::{
            FakeClock, FakeInputSender, FakeReadings, InMemoryConfigStore,
        };
        use plinth_application::SystemReadings;
        use plinth_infra::keybinds_static::StaticKeybindProvider;
        use plinth_infra::template_dir::TemplatePackage;

        const CLOCK: &str = r#"schema_version: "1.0"
metadata: { game: "World of Warcraft", version: "1.0", author: "plinth" }
pages:
  - id: main
    components:
      - { id: clock, position: { row: 0, col: 0 }, label: "{value}", show: { source: clock } }
sidebar: { default_side: right, components: [] }
"#;
        let time = plinth_domain::LocalTime {
            year: 2026,
            month: 12,
            day: 10,
            hour: 13,
            minute: 5,
            second: 0,
        };
        let readings = Arc::new(FakeReadings::at(time));
        let mut panel = Panel::new(
            &TemplatePackage::single_file(CLOCK),
            StaticKeybindProvider::demo(),
            FakeInputSender::new(),
            FakeClock::new(),
            InMemoryConfigStore::default(),
            crate::panel::PANEL_SIZE,
        )
        .expect("the template loads");
        panel.set_readings(Arc::clone(&readings) as Arc<dyn SystemReadings>);
        let panel = Mutex::new(panel);
        let emitted = std::cell::Cell::new(0);
        let start = Instant::now();
        let read = |at: Duration| read_once(&panel, start + at, || emitted.set(emitted.get() + 1));

        read(ms(0));
        assert_eq!(emitted.get(), 1);
        // Not due, then due with the same minute: nothing to tell.
        read(ms(500));
        read(ms(1000));
        assert_eq!(emitted.get(), 1);
        assert_eq!(readings.local_time_calls(), 2);
        readings.set_time(Some(plinth_domain::LocalTime { minute: 6, ..time }));
        read(ms(2000));
        assert_eq!(emitted.get(), 2);
        assert_eq!(panel.lock().unwrap().input().recorded(), vec![]);
    }
}
