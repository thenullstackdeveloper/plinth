//! When the panel reads what its buttons show: a [`Schedule`] of which
//! button is due, and the thread that reads them and tells the UI when what
//! it shows changed.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use plinth_application::{
    Clock, ConfigStore, GameKeybindProvider, InputSender, ReadError, SystemReadings, ASK_EVERY,
};
use plinth_domain::{ComponentId, LocalTime, MemoryUse};
use tauri::{Emitter, Manager};

use crate::commands::AppPanel;
use crate::panel::Panel;
use crate::panels::{tell_screen, Changed, Panels};
use crate::plugins::{tell_stopped, KeptPlugins, Screen};
use crate::say::language_now;

/// Event telling the UI the value or the face of a button on screen changed,
/// or how much the pictures move, so it asks for the view again, without its
/// images. Same name in
/// `ui/src/adapters/panelApi.ts`.
pub const READINGS_CHANGED_EVENT: &str = "panel-readings";

/// How often the reading thread looks at which button is due.
pub const READ_EVERY: Duration = Duration::from_millis(100);

/// How long a look asks the widgets of a panel. The panel does not answer
/// meanwhile: past it, who is left waits for the next look. It is measured before
/// each question, so a look takes this and one question more at the most.
pub const ASK_FOR: Duration = Duration::from_millis(30);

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

    /// The buttons of `ids` are due again at once: there was no time for them, or
    /// the user changed a setting of their widgets.
    pub fn again(&mut self, ids: &[ComponentId]) {
        for id in ids {
            self.next.remove(id);
        }
    }

    /// Forgets every button: each is due at once.
    pub fn clear(&mut self) {
        self.next.clear();
    }
}

/// What the panels read the system through, so that they all read the same:
/// within a round each thing is asked once, and the answer, or why there is
/// none, is for them all. The CPU load is measured since the time before, so a
/// second panel that asked would measure nothing.
pub struct RoundReadings {
    readings: Arc<dyn SystemReadings>,
    round: Mutex<Round>,
}

/// What was read in a round.
#[derive(Default)]
struct Round {
    local_time: Option<Result<LocalTime, ReadError>>,
    cpu_load: Option<Result<Option<u8>, ReadError>>,
    memory: Option<Result<MemoryUse, ReadError>>,
}

impl RoundReadings {
    pub fn new(readings: Arc<dyn SystemReadings>) -> Self {
        Self {
            readings,
            round: Mutex::new(Round::default()),
        }
    }

    fn round(&self) -> MutexGuard<'_, Round> {
        self.round.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Forgets what was read: the next to ask reads it again.
    pub fn new_round(&self) {
        *self.round() = Round::default();
    }
}

impl SystemReadings for RoundReadings {
    fn local_time(&self) -> Result<LocalTime, ReadError> {
        let read = || self.readings.local_time();
        self.round().local_time.get_or_insert_with(read).clone()
    }

    fn cpu_load(&self) -> Result<Option<u8>, ReadError> {
        let read = || self.readings.cpu_load();
        self.round().cpu_load.get_or_insert_with(read).clone()
    }

    fn memory(&self) -> Result<MemoryUse, ReadError> {
        let read = || self.readings.memory();
        self.round().memory.get_or_insert_with(read).clone()
    }
}

/// What the widgets of a panel were told last of the system, and when it was read.
#[derive(Default)]
pub struct LastRead {
    cpu_load: Option<(Instant, Result<Option<u8>, ReadError>)>,
    memory: Option<(Instant, Result<MemoryUse, ReadError>)>,
}

/// What the widgets of a panel read the system through at `now`: what was read less than
/// [`ASK_EVERY`] ago is not read again. Who was left for the next look, and who is asked
/// again because the user changed a setting, are told the same as the others: a CPU load
/// measured a moment after another says little.
pub struct ForWidgets<'a> {
    readings: &'a dyn SystemReadings,
    last: Mutex<&'a mut LastRead>,
    now: Instant,
}

impl<'a> ForWidgets<'a> {
    pub fn new(readings: &'a dyn SystemReadings, last: &'a mut LastRead, now: Instant) -> Self {
        Self {
            readings,
            last: Mutex::new(last),
            now,
        }
    }

    fn recent<T: Clone>(&self, last: &mut Option<(Instant, T)>, read: impl FnOnce() -> T) -> T {
        if let Some((_, known)) = last.as_ref().filter(|(at, _)| self.now < *at + ASK_EVERY) {
            return known.clone();
        }
        let now = read();
        *last = Some((self.now, now.clone()));
        now
    }
}

impl SystemReadings for ForWidgets<'_> {
    fn local_time(&self) -> Result<LocalTime, ReadError> {
        self.readings.local_time()
    }

    fn cpu_load(&self) -> Result<Option<u8>, ReadError> {
        let mut last = self.last.lock().unwrap_or_else(PoisonError::into_inner);
        self.recent(&mut last.cpu_load, || self.readings.cpu_load())
    }

    fn memory(&self) -> Result<MemoryUse, ReadError> {
        let mut last = self.last.lock().unwrap_or_else(PoisonError::into_inner);
        self.recent(&mut last.memory, || self.readings.memory())
    }
}

/// One look of the reading thread: takes the panel, reads what is due at
/// `now` ([`Panel::read_due_while`]), asking its widgets for [`ASK_FOR`], and,
/// once the panel is let go, calls `emit`
/// if what a button shows changed. It takes a panel a panicked thread left
/// behind all the same.
pub fn read_once<I, P, C, S>(panel: &Mutex<Panel<I, P, C, S>>, now: Instant, emit: impl Fn())
where
    I: InputSender,
    P: GameKeybindProvider,
    C: Clock,
    S: ConfigStore,
{
    let mut panel = panel.lock().unwrap_or_else(PoisonError::into_inner);
    let start = Instant::now();
    let changed = panel.read_due_while(now, &mut || start.elapsed() < ASK_FOR);
    drop(panel);
    if changed {
        emit();
    }
}

/// One round of the reading thread: a look at each panel at `now`
/// ([`read_once`]), and what they read is the same for them all. One that a
/// press has is read in the next round, if there are others
/// ([`Panels::is_for_later`]).
pub fn read_all(
    readings: &RoundReadings,
    screen: (&Mutex<AppPanel>, &dyn Fn(Changed)),
    panels: &Panels,
    now: Instant,
) {
    readings.new_round();
    panels.each(screen, |panel, changed| {
        if !panels.is_for_later(panel) {
            read_once(panel, now, || changed(Changed::Readings));
        }
    });
}

/// Starts the thread that reads what the buttons of every panel show, through
/// `readings`, which the panels have too: every [`READ_EVERY`] it reads the
/// ones due and tells each panel when what it shows changed, and turns off the
/// widgets that fail ([`tell_stopped`]). It always looks,
/// with or without a button to read: a look with none due takes the panel
/// for a moment and reads nothing. It never sends a key.
pub fn start_reading(app: &tauri::AppHandle, readings: Arc<RoundReadings>) -> std::io::Result<()> {
    let handle = app.clone();
    std::thread::Builder::new()
        .name("plinth-readings".into())
        .spawn(move || {
            let panel = handle.state::<Mutex<AppPanel>>();
            let panels = handle.state::<Panels>();
            let plugins = handle.state::<KeptPlugins>();
            let tell = |what| tell_screen(&handle, what);
            let emit = |event: &str| {
                if let Err(e) = handle.emit(event, ()) {
                    eprintln!("plinth: could not tell that a plugin stopped ({event}): {e}");
                }
            };
            loop {
                let screen: Screen<'_> = (&panel, &tell);
                read_all(&readings, screen, &panels, Instant::now());
                tell_stopped(&plugins, screen, &panels, language_now(&handle), &emit);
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

    /// Only those there was no time for, and only once more.
    #[test]
    fn a_button_left_for_later_is_due_in_the_next_look() {
        let mut schedule = Schedule::new();
        let start = Instant::now();
        let visible = ["a", "b", "c"].map(|one| (id(one), ms(2000)));
        assert_eq!(schedule.due(start, &visible).len(), 3);

        schedule.again(&[id("c"), id("b")]);

        // In the order they are in, and not in the one they were left.
        assert_eq!(
            schedule.due(start + READ_EVERY, &visible),
            vec![id("b"), id("c")]
        );
        assert!(schedule.due(start + ms(1999), &visible).is_empty());
        // Each goes on from when it was read.
        assert_eq!(schedule.due(start + ms(2000), &visible), vec![id("a")]);
        assert_eq!(
            schedule.due(start + READ_EVERY + ms(2000), &visible),
            vec![id("b"), id("c")]
        );

        // One that is gone from the screen is not looked for.
        schedule.again(&[id("gone")]);
        assert!(schedule.due(start + ms(2200), &visible).is_empty());
        schedule.again(&[]);
        assert!(schedule.due(start + ms(2300), &visible).is_empty());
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

    /// Each thing once a round, also when it has no answer or cannot be read.
    #[test]
    fn each_thing_is_read_once_a_round() {
        use plinth_application::testing::FakeReadings;

        let time = LocalTime {
            year: 2026,
            month: 12,
            day: 30,
            hour: 9,
            minute: 41,
            second: 0,
        };
        let system = Arc::new(FakeReadings::at(time));
        let round = RoundReadings::new(Arc::clone(&system) as Arc<dyn SystemReadings>);
        let asked = || {
            (
                system.local_time_calls(),
                system.cpu_load_calls(),
                system.memory_calls(),
            )
        };

        // Nothing is read before somebody asks.
        round.new_round();
        assert_eq!(asked(), (0, 0, 0));

        system.set_cpu_load(Ok(None));
        for _ in 0..3 {
            assert_eq!(round.local_time(), Ok(time));
            assert_eq!(round.cpu_load(), Ok(None));
            assert!(round.memory().is_err());
        }
        assert_eq!(asked(), (1, 1, 1));

        // What changed is seen in the next one, and not before.
        system.set_cpu_load(Ok(Some(40)));
        system.set_time(None);
        assert_eq!(round.cpu_load(), Ok(None));
        round.new_round();
        for _ in 0..2 {
            assert_eq!(round.cpu_load(), Ok(Some(40)));
            assert!(round.local_time().is_err());
        }
        assert_eq!(asked(), (2, 2, 1));
    }

    #[test]
    fn read_once_tells_only_a_change() {
        use plinth_application::testing::{
            FakeClock, FakeInputSender, FakeReadings, InMemoryConfigStore,
        };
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
