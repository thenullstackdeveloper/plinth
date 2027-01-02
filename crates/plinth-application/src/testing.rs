//! Reusable fakes for the application and infra tests. Behind the `testing`
//! feature so they are not compiled into production builds.

use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, BTreeSet};
use std::ops::RangeInclusive;
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use plinth_domain::testing::{choice, word};
use plinth_domain::theme::Tone;
use plinth_domain::{
    ActionCatalog, ComponentId, GameAction, KeyBinding, LanguageTag, LauncherName, Level,
    LocalTime, MemoryUse, ParamValue, ScanCode, SidebarSide, Template, TokenPath, WidgetAnswer,
    WidgetAsk, WidgetName, WidgetValue, Word,
};

use crate::app_templates::{Association, Front, OpenApp, Run};
use crate::devices::Devices;
use crate::ports::{
    ApplicationsStore, Background, Clock, ConfigStore, CursorKeeper, DeviceStore, DisplayNames,
    DisplayPrefs, DisplayWatcher, FrontAppReader, GameKeybindProvider, InputError, InputSender,
    KeyEvent, KeySize, KeyStateReader, KeyValue, LaunchError, Launchers, Layout, LoopJob, Motion,
    MovingPictures, OpenApps, PlacementError, PluginPrefs, PluginStore, Prefs, ProviderError,
    ReadError, ResolveError, ScreenNotice, ScreenWatcher, StoreError, StoreProblem, SystemReadings,
    TemplateError, TemplateSource, WatchError, WindowPlacement,
};
use crate::widgets::{
    LookCard, PartCard, PartKind, Said, Setting, SettingKind, Shape, Stopped, WidgetCard,
    WidgetError, WidgetRead, Widgets,
};

/// `SystemReadings` that answer what the test sets, and count how many
/// times each method was asked. Until a value is set, its method fails.
pub struct FakeReadings {
    time: Mutex<Option<LocalTime>>,
    cpu_load: Mutex<Result<Option<u8>, ReadError>>,
    memory: Mutex<Option<MemoryUse>>,
    local_time_calls: AtomicUsize,
    cpu_load_calls: AtomicUsize,
    memory_calls: AtomicUsize,
}

impl Default for FakeReadings {
    fn default() -> Self {
        Self {
            time: Mutex::new(None),
            cpu_load: Mutex::new(Err(ReadError("the CPU load was not set".into()))),
            memory: Mutex::new(None),
            local_time_calls: AtomicUsize::new(0),
            cpu_load_calls: AtomicUsize::new(0),
            memory_calls: AtomicUsize::new(0),
        }
    }
}

impl FakeReadings {
    pub fn new() -> Self {
        Self::default()
    }

    /// Readings whose local time is `time`.
    pub fn at(time: LocalTime) -> Self {
        let readings = Self::new();
        readings.set_time(Some(time));
        readings
    }

    /// From now on `local_time` answers `time`, or fails with `None`.
    pub fn set_time(&self, time: Option<LocalTime>) {
        *self.time.lock().unwrap() = time;
    }

    /// How many times `local_time` was asked.
    pub fn local_time_calls(&self) -> usize {
        self.local_time_calls.load(Ordering::SeqCst)
    }

    /// From now on `cpu_load` answers `load`.
    pub fn set_cpu_load(&self, load: Result<Option<u8>, ReadError>) {
        *self.cpu_load.lock().unwrap() = load;
    }

    /// How many times `cpu_load` was asked.
    pub fn cpu_load_calls(&self) -> usize {
        self.cpu_load_calls.load(Ordering::SeqCst)
    }

    /// From now on `memory` answers `memory`, or fails with `None`.
    pub fn set_memory(&self, memory: Option<MemoryUse>) {
        *self.memory.lock().unwrap() = memory;
    }

    /// How many times `memory` was asked.
    pub fn memory_calls(&self) -> usize {
        self.memory_calls.load(Ordering::SeqCst)
    }
}

impl SystemReadings for FakeReadings {
    fn local_time(&self) -> Result<LocalTime, ReadError> {
        self.local_time_calls.fetch_add(1, Ordering::SeqCst);
        self.time
            .lock()
            .unwrap()
            .ok_or_else(|| ReadError("the clock was not set".into()))
    }

    fn cpu_load(&self) -> Result<Option<u8>, ReadError> {
        self.cpu_load_calls.fetch_add(1, Ordering::SeqCst);
        self.cpu_load.lock().unwrap().clone()
    }

    fn memory(&self) -> Result<MemoryUse, ReadError> {
        self.memory_calls.fetch_add(1, Ordering::SeqCst);
        self.memory
            .lock()
            .unwrap()
            .ok_or_else(|| ReadError("the memory was not set".into()))
    }
}

/// An `InputSender` that records emitted events in order, without touching the OS.
#[derive(Default)]
pub struct FakeInputSender {
    pub events: RefCell<Vec<KeyEvent>>,
    /// One entry per `emit` call, to tell one batch from several.
    pub batches: RefCell<Vec<Vec<KeyEvent>>>,
}

impl FakeInputSender {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn recorded(&self) -> Vec<KeyEvent> {
        self.events.borrow().clone()
    }

    /// The events grouped by the `emit` call that sent them.
    pub fn batches(&self) -> Vec<Vec<KeyEvent>> {
        self.batches.borrow().clone()
    }
}

impl InputSender for FakeInputSender {
    fn emit(&self, events: &[KeyEvent]) -> Result<(), InputError> {
        self.events.borrow_mut().extend_from_slice(events);
        self.batches.borrow_mut().push(events.to_vec());
        Ok(())
    }
}

/// An `InputSender` whose `n`th `emit` fails, counting from 1, and maybe
/// every one after it. The others go through, and it records only those.
pub struct FailingInputSender {
    fails: RangeInclusive<usize>,
    calls: Cell<usize>,
    batches: RefCell<Vec<Vec<KeyEvent>>>,
}

impl FailingInputSender {
    /// A sender whose `n`th call to `emit` fails, with `InputError::System("emit n
    /// failed")`.
    pub fn failing_at(n: usize) -> Self {
        Self::failing(n..=n)
    }

    /// As [`failing_at`](Self::failing_at), but every call after the `n`th
    /// fails too, each with its own number.
    pub fn failing_from(n: usize) -> Self {
        Self::failing(n..=usize::MAX)
    }

    fn failing(fails: RangeInclusive<usize>) -> Self {
        Self {
            fails,
            calls: Cell::new(0),
            batches: RefCell::new(Vec::new()),
        }
    }

    /// The batches it sent, one per `emit` that went through.
    pub fn batches(&self) -> Vec<Vec<KeyEvent>> {
        self.batches.borrow().clone()
    }
}

impl InputSender for FailingInputSender {
    fn emit(&self, events: &[KeyEvent]) -> Result<(), InputError> {
        let call = self.calls.get() + 1;
        self.calls.set(call);
        if self.fails.contains(&call) {
            return Err(InputError::System(format!("emit {call} failed")));
        }
        self.batches.borrow_mut().push(events.to_vec());
        Ok(())
    }
}

/// What a [`FakeKeyboard`] has seen, and how it is now.
#[derive(Debug, Default)]
struct Keys {
    batches: Vec<Vec<KeyEvent>>,
    down: BTreeSet<u16>,
    forgotten: Vec<ScanCode>,
    refuses: Option<usize>,
    /// How many more sends take nothing.
    refuses_all: usize,
}

/// The keyboard of the system: which keys are down, by what was sent and by
/// the hand of the user, and every batch it took, in order. Clones are the
/// same keyboard, and any thread may use it.
#[derive(Debug, Clone, Default)]
pub struct FakeKeyboard {
    keys: Arc<Mutex<Keys>>,
    sent: Arc<Condvar>,
}

impl FakeKeyboard {
    /// The longest [`FakeKeyboard::until`] waits: only a test that fails does.
    pub const PATIENCE: Duration = Duration::from_secs(20);

    pub fn new() -> Self {
        Self::default()
    }

    fn keys(&self) -> MutexGuard<'_, Keys> {
        self.keys.lock().unwrap()
    }

    /// What it took, one entry per `emit`: of a batch it refused, the events
    /// before the refusal. An `emit` of nothing is an entry too.
    pub fn batches(&self) -> Vec<Vec<KeyEvent>> {
        self.keys().batches.clone()
    }

    /// The batches since the last time it was asked.
    pub fn take(&self) -> Vec<Vec<KeyEvent>> {
        std::mem::take(&mut self.keys().batches)
    }

    /// The keys that are down, in the order of their codes.
    pub fn down(&self) -> Vec<u16> {
        self.keys().down.iter().copied().collect()
    }

    /// The keys it was told are up already, oldest first.
    pub fn forgotten(&self) -> Vec<ScanCode> {
        self.keys().forgotten.clone()
    }

    /// The next `emit` takes only its first `sent` events and is refused.
    pub fn refuse_next(&self, sent: usize) {
        self.keys().refuses = Some(sent);
    }

    /// The next `times` that something is sent nothing is taken, as with the
    /// session locked.
    pub fn refuse_all(&self, times: usize) {
        self.keys().refuses_all = times;
    }

    /// How many of those are left.
    pub fn refusals_left(&self) -> usize {
        self.keys().refuses_all
    }

    /// The user lets `key` go by hand.
    pub fn lift(&self, key: ScanCode) {
        self.keys().down.remove(&key.0);
    }

    /// Whether the batches become as `seen` says before `time` goes by.
    pub fn within(&self, time: Duration, seen: impl Fn(&[Vec<KeyEvent>]) -> bool) -> bool {
        let end = Instant::now() + time;
        let mut keys = self.keys();
        while !seen(&keys.batches) {
            let Some(left) = end.checked_duration_since(Instant::now()) else {
                return false;
            };
            keys = self.sent.wait_timeout(keys, left).unwrap().0;
        }
        true
    }

    /// Waits for the batches to be as `seen` says, and panics with `what` if
    /// they are not in time.
    pub fn until(&self, what: &str, seen: impl Fn(&[Vec<KeyEvent>]) -> bool) {
        assert!(
            self.within(Self::PATIENCE, seen),
            "never happened: {what}; it took {:?}",
            self.batches()
        );
    }
}

impl InputSender for FakeKeyboard {
    fn emit(&self, events: &[KeyEvent]) -> Result<(), InputError> {
        let mut keys = self.keys();
        if keys.refuses_all > 0 {
            keys.refuses_all -= 1;
            keys.refuses = Some(0);
        }
        let refused = keys.refuses.take().filter(|sent| *sent < events.len());
        let taken = &events[..refused.unwrap_or(events.len())];
        for event in taken {
            match event.value {
                KeyValue::Down => keys.down.insert(event.code.0),
                KeyValue::Up => keys.down.remove(&event.code.0),
            };
        }
        if refused != Some(0) {
            keys.batches.push(taken.to_vec());
        }
        drop(keys);
        self.sent.notify_all();
        match refused {
            Some(sent) => Err(InputError::Refused {
                sent,
                total: events.len(),
            }),
            None => Ok(()),
        }
    }

    fn forget(&self, keys: &[ScanCode]) {
        self.keys().forgotten.extend_from_slice(keys);
    }
}

impl KeyStateReader for FakeKeyboard {
    fn is_down(&self, key: ScanCode) -> bool {
        self.keys().down.contains(&key.0)
    }
}

/// A `KeyStateReader` that answers "down" for every key but the ones the
/// test lets go, and counts what it was asked.
#[derive(Default)]
pub struct FakeKeyState {
    up: Mutex<Vec<ScanCode>>,
    reads: AtomicUsize,
}

impl FakeKeyState {
    pub fn new() -> Self {
        Self::default()
    }

    /// From now on `key` reads up, as if the user let it go.
    pub fn release(&self, key: ScanCode) {
        let mut up = self.up.lock().unwrap();
        if !up.contains(&key) {
            up.push(key);
        }
    }

    /// From now on `key` reads down again.
    pub fn press(&self, key: ScanCode) {
        self.up.lock().unwrap().retain(|k| *k != key);
    }

    /// How many times a key was read.
    pub fn reads(&self) -> usize {
        self.reads.load(Ordering::SeqCst)
    }
}

impl KeyStateReader for FakeKeyState {
    fn is_down(&self, key: ScanCode) -> bool {
        self.reads.fetch_add(1, Ordering::SeqCst);
        !self.up.lock().unwrap().contains(&key)
    }
}

/// A `Background` that runs nothing and takes note of what it was asked:
/// every loop started, with its job, every loop told to stop, and how many
/// times every loop was told to stop at once.
#[derive(Default)]
pub struct RecordingBackground {
    started: Mutex<Vec<(ComponentId, LoopJob)>>,
    stopped: Mutex<Vec<ComponentId>>,
    stops_of_all: AtomicUsize,
}

impl RecordingBackground {
    pub fn new() -> Self {
        Self::default()
    }

    /// The loops started, oldest first, each with its job.
    pub fn started(&self) -> Vec<(ComponentId, LoopJob)> {
        self.started.lock().unwrap().clone()
    }

    /// The loops told to stop, oldest first.
    pub fn stopped(&self) -> Vec<ComponentId> {
        self.stopped.lock().unwrap().clone()
    }

    /// How many times every loop was told to stop at once.
    pub fn stops_of_all(&self) -> usize {
        self.stops_of_all.load(Ordering::SeqCst)
    }
}

impl Background for RecordingBackground {
    fn start(&self, id: ComponentId, job: LoopJob) {
        self.started.lock().unwrap().push((id, job));
    }

    fn stop(&self, id: &ComponentId) {
        self.stopped.lock().unwrap().push(id.clone());
    }

    fn stop_all(&self) {
        self.stops_of_all.fetch_add(1, Ordering::SeqCst);
    }
}

/// A `GameKeybindProvider` with a canned table and a fixed catalog.
pub struct FakeKeybindProvider {
    bindings: Vec<(GameAction, KeyBinding)>,
    catalog: ActionCatalog,
    pub refresh_calls: RefCell<u32>,
}

impl FakeKeybindProvider {
    pub fn new(bindings: Vec<(GameAction, KeyBinding)>, catalog: ActionCatalog) -> Self {
        Self {
            bindings,
            catalog,
            refresh_calls: RefCell::new(0),
        }
    }
}

impl GameKeybindProvider for FakeKeybindProvider {
    fn resolve(&self, action: &GameAction) -> Result<KeyBinding, ResolveError> {
        self.bindings
            .iter()
            .find(|(a, _)| a == action)
            .map(|(_, b)| b.clone())
            .ok_or_else(|| ResolveError::NotBound(action.clone()))
    }

    fn refresh(&mut self) -> Result<(), ProviderError> {
        *self.refresh_calls.borrow_mut() += 1;
        Ok(())
    }

    fn catalog(&self) -> ActionCatalog {
        self.catalog.clone()
    }
}

/// A `Clock` that records `sleep` durations without actually waiting.
#[derive(Default)]
pub struct FakeClock {
    pub sleeps: RefCell<Vec<Duration>>,
}

impl FakeClock {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn recorded_sleeps(&self) -> Vec<Duration> {
        self.sleeps.borrow().clone()
    }
}

impl Clock for FakeClock {
    fn sleep(&self, dur: Duration) {
        self.sleeps.borrow_mut().push(dur);
    }
}

/// A `CursorKeeper` that counts the times it was asked to restore the
/// pointer. The port is `Sync`, so the count is atomic.
#[derive(Debug, Default)]
pub struct FakeCursorKeeper {
    restores: AtomicUsize,
}

impl FakeCursorKeeper {
    pub fn new() -> Self {
        Self::default()
    }

    /// How many times `restore` was called.
    pub fn restores(&self) -> usize {
        self.restores.load(Ordering::SeqCst)
    }
}

impl CursorKeeper for FakeCursorKeeper {
    fn restore(&self) {
        self.restores.fetch_add(1, Ordering::SeqCst);
    }
}

/// `Launchers` that shows every launcher and opens each by taking note of
/// its name, in order, without opening anything.
#[derive(Debug, Default)]
pub struct ShowAllLaunchers {
    launched: Mutex<Vec<LauncherName>>,
}

impl ShowAllLaunchers {
    pub fn new() -> Self {
        Self::default()
    }

    /// The launchers it was asked to open, in order.
    pub fn launched(&self) -> Vec<LauncherName> {
        self.launched.lock().unwrap().clone()
    }
}

impl Launchers for ShowAllLaunchers {
    fn shows(&self, _name: &LauncherName) -> bool {
        true
    }

    fn names(&self) -> Vec<LauncherName> {
        Vec::new()
    }

    fn launch(&self, name: &LauncherName) -> Result<(), LaunchError> {
        self.launched.lock().unwrap().push(name.clone());
        Ok(())
    }
}

/// One thing that reached the input layer, the clock or the pointer, in the
/// order it happened.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Entry {
    Emit(Vec<KeyEvent>),
    Sleep(Duration),
    RestoreCursor,
}

/// An `InputSender`, a `Clock` and a `CursorKeeper` that write to one shared
/// log, so a test sees how batches, waits and restores of the pointer
/// interleave. Clones share the log: pass one as the sender and another as the
/// clock.
#[derive(Debug, Clone, Default)]
pub struct Timeline {
    entries: Arc<Mutex<Vec<Entry>>>,
}

impl Timeline {
    pub fn new() -> Self {
        Self::default()
    }

    /// Everything logged so far, oldest first.
    pub fn entries(&self) -> Vec<Entry> {
        self.entries.lock().unwrap().clone()
    }

    /// Forgets everything logged so far, for every clone.
    pub fn clear(&self) {
        self.entries.lock().unwrap().clear();
    }
}

impl InputSender for Timeline {
    fn emit(&self, events: &[KeyEvent]) -> Result<(), InputError> {
        self.entries
            .lock()
            .unwrap()
            .push(Entry::Emit(events.to_vec()));
        Ok(())
    }
}

impl Clock for Timeline {
    fn sleep(&self, dur: Duration) {
        self.entries.lock().unwrap().push(Entry::Sleep(dur));
    }
}

impl CursorKeeper for Timeline {
    fn restore(&self) {
        self.entries.lock().unwrap().push(Entry::RestoreCursor);
    }
}

/// A `TemplateSource` that returns an in-memory template.
pub struct InMemoryTemplateSource {
    template: Template,
}

impl InMemoryTemplateSource {
    pub fn new(template: Template) -> Self {
        Self { template }
    }
}

impl TemplateSource for InMemoryTemplateSource {
    fn load(&self, _reference: &str) -> Result<Template, TemplateError> {
        Ok(self.template.clone())
    }
}

/// An in-memory `ConfigStore` that counts its saves.
pub struct InMemoryConfigStore {
    prefs: RefCell<Prefs>,
    saves: Cell<usize>,
    refuses: RefCell<Option<StoreError>>,
}

impl InMemoryConfigStore {
    pub fn new(prefs: Prefs) -> Self {
        Self {
            prefs: RefCell::new(prefs),
            saves: Cell::new(0),
            refuses: RefCell::new(None),
        }
    }

    /// From now on nothing is saved, for `why`; or it is again, with `None`.
    pub fn refuse(&self, why: Option<StoreError>) {
        *self.refuses.borrow_mut() = why;
    }

    /// How many times `save` was called.
    pub fn saves(&self) -> usize {
        self.saves.get()
    }
}

impl Default for InMemoryConfigStore {
    fn default() -> Self {
        Self::new(Prefs {
            sidebar_side: SidebarSide::Right,
            last_template: None,
            display: DisplayPrefs::default(),
            key_size: KeySize::default(),
            layout: Layout::default(),
            motion: Motion::default(),
            moving_pictures: MovingPictures::default(),
            keep_mouse_off: true,
            keep_windows_off: true,
            panel_on_screen: true,
            upright_bar: crate::devices::UprightBar::default(),
            language: None,
        })
    }
}

impl ConfigStore for InMemoryConfigStore {
    fn load(&self) -> Result<Prefs, StoreError> {
        Ok(self.prefs.borrow().clone())
    }

    fn save(&self, prefs: &Prefs) -> Result<(), StoreError> {
        if let Some(why) = self.refuses.borrow().clone() {
            return Err(why);
        }
        *self.prefs.borrow_mut() = prefs.clone();
        self.saves.set(self.saves.get() + 1);
        Ok(())
    }
}

/// A `FrontAppReader` that says what the test puts in it.
pub struct FakeFrontApp {
    pub front: Front,
    pub running: bool,
}

impl FrontAppReader for FakeFrontApp {
    fn front(&mut self) -> Front {
        self.front.clone()
    }

    fn is_running(&self, _run: &Run) -> bool {
        self.running
    }
}

/// `OpenApps` with those the test says. A program is called by its path.
#[derive(Default)]
pub struct FakeOpenApps(pub Vec<OpenApp>);

impl OpenApps for FakeOpenApps {
    fn open(&self) -> Vec<OpenApp> {
        self.0.clone()
    }

    fn label_of(&self, path: &Path) -> String {
        path.display().to_string()
    }
}

/// An in-memory `ApplicationsStore` that counts its saves.
#[derive(Default)]
pub struct InMemoryApplications {
    all: Mutex<Vec<Association>>,
    saves: AtomicUsize,
}

impl InMemoryApplications {
    pub fn new(all: Vec<Association>) -> Self {
        Self {
            all: Mutex::new(all),
            saves: AtomicUsize::new(0),
        }
    }

    /// How many times `save` was called.
    pub fn saves(&self) -> usize {
        self.saves.load(Ordering::SeqCst)
    }
}

impl ApplicationsStore for InMemoryApplications {
    fn load(&self) -> Result<Vec<Association>, StoreError> {
        Ok(self.all.lock().unwrap().clone())
    }

    fn save(&self, all: &[Association]) -> Result<(), StoreError> {
        *self.all.lock().unwrap() = all.to_vec();
        self.saves.fetch_add(1, Ordering::SeqCst);
        Ok(())
    }
}

/// An in-memory `DeviceStore` that counts its saves, and fails while the test
/// says so: nothing in it changes then.
pub struct InMemoryDevices {
    all: Mutex<Devices>,
    saves: AtomicUsize,
    broken: Mutex<Option<StoreProblem>>,
}

impl InMemoryDevices {
    pub fn new(all: Devices) -> Self {
        Self {
            all: Mutex::new(all),
            saves: AtomicUsize::new(0),
            broken: Mutex::new(None),
        }
    }

    /// How many times `save` kept something.
    pub fn saves(&self) -> usize {
        self.saves.load(Ordering::SeqCst)
    }

    /// From now on it cannot be read nor written, for `problem`, or it can again.
    pub fn set_broken(&self, problem: Option<StoreProblem>) {
        *self.broken.lock().unwrap() = problem;
    }

    /// What it has, broken or not.
    pub fn kept(&self) -> Devices {
        self.all.lock().unwrap().clone()
    }

    fn check(&self) -> Result<(), StoreError> {
        match self.broken.lock().unwrap().clone() {
            Some(problem) => Err(StoreError {
                file: "devices.json",
                problem,
            }),
            None => Ok(()),
        }
    }
}

impl DeviceStore for InMemoryDevices {
    fn load(&self) -> Result<Devices, StoreError> {
        self.check()?;
        Ok(self.kept())
    }

    fn save(&self, all: &Devices) -> Result<(), StoreError> {
        self.check()?;
        *self.all.lock().unwrap() = all.clone();
        self.saves.fetch_add(1, Ordering::SeqCst);
        Ok(())
    }

    fn set_aside(&self) -> Result<(), StoreError> {
        self.set_broken(None);
        *self.all.lock().unwrap() = Devices::default();
        Ok(())
    }
}

/// An in-memory `PluginStore` that counts its saves, and fails to keep anything while
/// the test says so: nothing in it changes then.
#[derive(Default)]
pub struct InMemoryPlugins {
    all: Mutex<PluginPrefs>,
    saves: AtomicUsize,
    unwritable: AtomicBool,
}

impl InMemoryPlugins {
    pub fn new(all: PluginPrefs) -> Self {
        Self {
            all: Mutex::new(all),
            ..Self::default()
        }
    }

    /// How many times `save` kept something.
    pub fn saves(&self) -> usize {
        self.saves.load(Ordering::SeqCst)
    }

    /// From now on it cannot be written, or it can again.
    pub fn set_unwritable(&self, on: bool) {
        self.unwritable.store(on, Ordering::SeqCst);
    }

    pub fn kept(&self) -> PluginPrefs {
        self.all.lock().unwrap().clone()
    }
}

impl PluginStore for InMemoryPlugins {
    fn load(&self) -> Result<PluginPrefs, StoreError> {
        Ok(self.kept())
    }

    fn save(&self, prefs: &PluginPrefs) -> Result<(), StoreError> {
        if self.unwritable.load(Ordering::SeqCst) {
            return Err(StoreError {
                file: "plugins.json",
                problem: StoreProblem::NotWritten("the disk is full".into()),
            });
        }
        *self.all.lock().unwrap() = prefs.clone();
        self.saves.fetch_add(1, Ordering::SeqCst);
        Ok(())
    }
}

/// A no-op `WindowPlacement` (like the real Linux adapter).
#[derive(Default)]
pub struct NoopWindowPlacement;

impl WindowPlacement for NoopWindowPlacement {
    fn show_without_focus(&self) -> Result<(), PlacementError> {
        Ok(())
    }
}

/// A `DisplayWatcher` the test fires by hand: it keeps the last `on_change`
/// and calls it on [`FakeDisplayWatcher::fire`].
#[derive(Default)]
pub struct FakeDisplayWatcher {
    on_change: Mutex<Option<Box<dyn Fn() + Send>>>,
}

impl FakeDisplayWatcher {
    /// Tells the watcher the displays changed, as the system would.
    pub fn fire(&self) {
        if let Some(on_change) = self.on_change.lock().unwrap().as_ref() {
            on_change();
        }
    }
}

impl DisplayWatcher for FakeDisplayWatcher {
    fn watch(&self, on_change: Box<dyn Fn() + Send + 'static>) -> Result<(), WatchError> {
        *self.on_change.lock().unwrap() = Some(on_change);
        Ok(())
    }
}

type OnNotice = Box<dyn Fn(ScreenNotice) + Send>;

/// `DisplayNames` that answers what the test says.
#[derive(Default)]
pub struct FakeDisplayNames(pub BTreeMap<String, String>);

impl DisplayNames for FakeDisplayNames {
    fn names(&self) -> BTreeMap<String, String> {
        self.0.clone()
    }
}

/// A `ScreenWatcher` the test speaks for: it keeps the last `on_notice` and
/// calls it on [`FakeScreenWatcher::send`].
#[derive(Default)]
pub struct FakeScreenWatcher {
    on_notice: Mutex<Option<OnNotice>>,
}

impl FakeScreenWatcher {
    /// Gives the watcher `notice`, as the system would. Panics if nobody
    /// watches: a notice nobody hears would prove nothing.
    pub fn send(&self, notice: ScreenNotice) {
        let on_notice = self.on_notice.lock().unwrap();
        on_notice.as_ref().expect("somebody watches the screens")(notice);
    }
}

impl ScreenWatcher for FakeScreenWatcher {
    fn watch(
        &self,
        on_notice: Box<dyn Fn(ScreenNotice) + Send + 'static>,
    ) -> Result<(), WatchError> {
        *self.on_notice.lock().unwrap() = Some(on_notice);
        Ok(())
    }
}

/// A `ScreenWatcher` that cannot start, and counts how many times it was
/// asked to.
#[derive(Default)]
pub struct FailingScreenWatcher {
    calls: AtomicUsize,
}

impl FailingScreenWatcher {
    /// How many times `watch` was called.
    pub fn calls(&self) -> usize {
        self.calls.load(Ordering::SeqCst)
    }
}

impl ScreenWatcher for FailingScreenWatcher {
    fn watch(
        &self,
        _on_notice: Box<dyn Fn(ScreenNotice) + Send + 'static>,
    ) -> Result<(), WatchError> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        Err(WatchError("the screens cannot be watched".into()))
    }
}

fn said(english: &str) -> Said {
    Said::from([(LanguageTag::english(), english.to_string())])
}

/// A number in percent from 1 to 100, `default` when nobody says another.
fn percent(id: &str, default: i32, below: Option<&str>) -> Setting {
    Setting {
        id: word(id),
        label: said(id),
        kind: SettingKind::Number {
            min: 1,
            max: 100,
            default,
            percent: true,
        },
        below: below.map(word),
    }
}

fn one_of(id: &str, options: [&str; 2]) -> Setting {
    Setting {
        id: word(id),
        label: said(id),
        kind: SettingKind::Choice {
            of: options.map(|one| (word(one), said(one))).to_vec(),
            default: word(options[0]),
        },
        below: None,
    }
}

fn colour(id: &str, on_key: bool, from: &str, tone: Option<Tone>) -> PartCard {
    PartCard {
        id: word(id),
        label: said(id),
        on_key,
        kind: PartKind::Colour {
            from: TokenPath::new(from).expect("a part takes its colour from a token"),
            tone,
        },
    }
}

/// The card of `performance-meter` in English, with two looks: `radar`, whose
/// key does not change with the warning and beats in the alarm, and `gauge`, whose
/// key does, and never beats.
pub fn performance_meter_card() -> WidgetCard {
    const BACKGROUND: &str = "color.button.background.rest";
    const TEXT: &str = "color.button.text.rest";
    const BORDER: &str = "color.button.border";
    const ICON: &str = "color.button.icon.rest";
    let image = |id: &str| PartCard {
        id: word(id),
        label: said(id),
        on_key: true,
        kind: PartKind::Image,
    };
    let of_the_alarm = [
        colour("key_alarm", true, BACKGROUND, Some(Tone::Danger)),
        colour("text_alarm", true, TEXT, Some(Tone::Danger)),
        colour("border_alarm", true, BORDER, Some(Tone::Danger)),
    ];
    let of_the_radar = [image("glass"), image("glass_alarm")];
    let of_the_gauge = ["glass", "glass_warn", "glass_alarm"].map(image);
    let radar = [
        colour("signal", false, ICON, None),
        colour("signal_alarm", false, BORDER, Some(Tone::Danger)),
        colour("mark", false, BORDER, Some(Tone::Danger)),
        PartCard {
            id: word("turn"),
            label: said("turn"),
            on_key: false,
            kind: PartKind::Time {
                min_ms: 1000,
                max_ms: 20000,
                default_ms: 4000,
            },
        },
    ];
    let gauge = [
        colour("fill", false, ICON, None),
        colour("fill_warn", false, ICON, Some(Tone::Warning)),
        colour("fill_alarm", false, ICON, Some(Tone::Danger)),
        colour("key_warn", true, BACKGROUND, Some(Tone::Warning)),
        colour("text_warn", true, TEXT, Some(Tone::Warning)),
        colour("border_warn", true, BORDER, Some(Tone::Warning)),
    ];
    WidgetCard {
        name: WidgetName::new("performance-meter").expect("it is a name of a widget"),
        version: [1, 0, 0],
        author: "Plinth".into(),
        title: said("Performance Meter"),
        description: said("The load of the CPU or the memory in use."),
        reads: vec![WidgetRead::Cpu, WidgetRead::Memory],
        params: vec![
            one_of("measure", ["cpu", "memory"]),
            one_of("unit", ["percent", "gb"]),
        ],
        settings: vec![
            percent("cpu_warn", 70, Some("cpu_alarm")),
            percent("cpu_alarm", 80, None),
            percent("memory_warn", 85, Some("memory_alarm")),
            percent("memory_alarm", 95, None),
        ],
        looks: vec![
            LookCard {
                id: word("radar"),
                label: said("Radar"),
                shape: Shape::Square,
                warn_key: false,
                beats: true,
                parts: [&radar[..], &of_the_alarm, &of_the_radar].concat(),
            },
            LookCard {
                id: word("gauge"),
                label: said("Gauge"),
                shape: Shape::Square,
                warn_key: true,
                beats: false,
                parts: [&gauge[..], &of_the_alarm, &of_the_gauge].concat(),
            },
        ],
    }
}

type Brain = dyn Fn(&WidgetAsk) -> Result<WidgetAnswer, WidgetError> + Send + Sync;

/// One widget, `performance-meter`, with a brain the test can change. Keeps what
/// it is asked and how each question is said to have ended.
pub struct FakeWidgets {
    card: Arc<WidgetCard>,
    brain: Mutex<Arc<Brain>>,
    asks: Mutex<Vec<WidgetAsk>>,
    settled: Mutex<Vec<Result<(), WidgetError>>>,
    /// How many questions in a row have failed.
    failures: AtomicUsize,
}

impl Default for FakeWidgets {
    fn default() -> Self {
        Self::new()
    }
}

impl FakeWidgets {
    /// With the card of [`performance_meter_card`] and a brain that says what
    /// is measured in percent, as the real one does.
    pub fn new() -> Self {
        Self::with_card(performance_meter_card())
    }

    pub fn with_card(card: WidgetCard) -> Self {
        Self {
            card: Arc::new(card),
            brain: Mutex::new(Arc::new(|ask| Ok(Self::measured(ask)))),
            asks: Mutex::default(),
            settled: Mutex::default(),
            failures: AtomicUsize::new(0),
        }
    }

    /// What the real brain answers to `ask`, in percent.
    pub fn measured(ask: &WidgetAsk) -> WidgetAnswer {
        let memory = ask.params.get(&word("measure")) == Some(&choice("memory"));
        let (read, of) = if memory {
            (ask.readings.memory.map(|memory| memory.percent()), "memory")
        } else {
            (ask.readings.cpu, "cpu")
        };
        let limit = |which: &str| match ask.settings.get(&word(&format!("{of}_{which}"))) {
            Some(ParamValue::Number(limit)) => *limit,
            other => panic!("the brain was not told `{of}_{which}`: {other:?}"),
        };
        let (warn, alarm) = (limit("warn"), limit("alarm"));
        let fill = read.map_or(0, i32::from);
        let level = match read {
            Some(_) if fill >= alarm => Level::Alarm,
            Some(_) if fill >= warn => Level::Warn,
            _ => Level::Ok,
        };
        let mark = if level == Level::Warn {
            (warn / 10).max(1)
        } else {
            0
        };
        WidgetAnswer {
            value: read.map(WidgetValue::Percent),
            level,
            numbers: [("fill", fill), ("points", fill / 10), ("mark", mark)]
                .into_iter()
                .map(|(name, number)| (word(name), number))
                .collect(),
        }
    }

    /// From now on the brain answers what `brain` says.
    pub fn set_brain(
        &self,
        brain: impl Fn(&WidgetAsk) -> Result<WidgetAnswer, WidgetError> + Send + Sync + 'static,
    ) {
        *self.brain.lock().unwrap() = Arc::new(brain);
    }

    /// What the brain was asked, in order.
    pub fn asks(&self) -> Vec<WidgetAsk> {
        self.asks.lock().unwrap().clone()
    }

    /// How each question was said to have ended, in order.
    pub fn settled(&self) -> Vec<Result<(), WidgetError>> {
        self.settled.lock().unwrap().clone()
    }
}

impl Widgets for FakeWidgets {
    fn cards(&self) -> Vec<Arc<WidgetCard>> {
        vec![Arc::clone(&self.card)]
    }

    fn card(&self, name: &WidgetName) -> Option<Arc<WidgetCard>> {
        (*name == self.card.name).then(|| Arc::clone(&self.card))
    }

    fn ask(&self, ask: &WidgetAsk) -> Result<WidgetAnswer, WidgetError> {
        if ask.name != self.card.name {
            return Err(WidgetError::Unknown);
        }
        self.asks.lock().unwrap().push(ask.clone());
        let brain = Arc::clone(&self.brain.lock().unwrap());
        brain(ask)
    }

    fn look(&self, name: &WidgetName, look: &Word) -> Option<Arc<str>> {
        let card = self.card(name)?;
        card.looks.iter().find(|one| one.id == *look)?;
        let svg = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 100 100"/>"#;
        Some(Arc::from(svg))
    }

    fn settle(&self, _name: &WidgetName, result: Result<(), &WidgetError>) -> Option<Stopped> {
        self.settled
            .lock()
            .unwrap()
            .push(result.map_err(Clone::clone));
        // As those of Plinth count them.
        let Err(why) = result else {
            self.failures.store(0, Ordering::SeqCst);
            return None;
        };
        if matches!(why, WidgetError::Off | WidgetError::Unknown) {
            return None;
        }
        let failures = self.failures.fetch_add(1, Ordering::SeqCst) + 1;
        (failures == 3).then(|| Stopped { why: why.clone() })
    }
}
