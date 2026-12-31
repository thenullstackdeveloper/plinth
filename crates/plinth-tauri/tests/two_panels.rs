//! Two panels and one keyboard. Each is the real panel, with the loops, the
//! gate and the thread functions the application gives it; only the keyboard
//! they share and the waits of the keys are made up.

use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use plinth_application::key_hub::CHORD_WAIT;
use plinth_application::ports::{KeySize, KeyStateReader, Layout, Motion};
use plinth_application::testing::{FakeKeyboard, FakeReadings, InMemoryConfigStore};
use plinth_application::{
    Background, Clock, ConfigStore, DeviceId, DevicePrefs, HubSender, InputSender, KeyEvent,
    KeyHub, PanelId, SystemReadings, UprightBar,
};
use plinth_domain::{Gesture, ScanCode, SidebarSide};
use plinth_infra::keybinds_static::StaticKeybindProvider;
use plinth_infra::template_dir::{TemplateDir, TemplatePackage};
use plinth_tauri_lib::background::ThreadBackground;
use plinth_tauri_lib::commands::{answer_button, ButtonInput};
use plinth_tauri_lib::panel::{Answer, NavIntentDto, Panel, PANEL_SIZE};
use plinth_tauri_lib::panels::settle_device;
use plinth_tauri_lib::press_gate::PressGate;
use plinth_tauri_lib::readings::{read_once, RoundReadings};
use plinth_tauri_lib::say::UiLanguage;
use plinth_tauri_lib::templates::TemplateFolders;
use plinth_tauri_lib::{release_on_exit, watch_once};

/// The template both have.
const TEMPLATE: &str = r#"schema_version: "1.0"
metadata: { game: "World of Warcraft", version: "1.0", author: "plinth" }
pages:
  - id: main
    components:
      - { id: run, position: { row: 0, col: 0 }, hold: "shift+w", label: "Run" }
      - { id: walk, position: { row: 0, col: 1 }, hold: "w", label: "Walk" }
      - { id: stay, position: { row: 0, col: 2 }, hold: "w", stop_on_key: false, label: "Stay" }
      - { id: aim, position: { row: 0, col: 3 }, hold: "q", label: "Aim" }
      - { id: farm, position: { row: 0, col: 4 }, loop: { keys: "f", every_ms: 20 }, label: "Farm" }
      - { id: spin, position: { row: 1, col: 0 }, loop: { keys: "w", every_ms: 20 }, label: "Spin" }
      - { id: push, position: { row: 1, col: 1 }, repeat: { keys: "w", every_ms: 20 }, label: "Push" }
      - id: pace
        position: { row: 1, col: 2 }
        label: "Pace"
        steps: [{ keys: "1" }, { wait_ms: 500 }, { keys: "2" }]
      - { id: cast, position: { row: 1, col: 3 }, keys: "ctrl+1", label: "Cast" }
      - { id: mark, position: { row: 1, col: 4 }, keys: "5", label: "Mark" }
  - id: second
    components:
      - id: mode
        position: { row: 0, col: 0 }
        keys: "m"
        label: "Off"
        show: { source: self.toggle, states: [{ value: on, label: "On" }] }
      - { id: cpu, position: { row: 0, col: 1 }, label: "{value}", show: { source: system.cpu } }
sidebar:
  default_side: right
  components:
    - { id: lock, position: { row: 0, col: 0 }, action: "app.toggle_lock", label: "Lock" }
"#;

/// Another one, to change to.
const OTHER: &str = r#"schema_version: "1.0"
metadata: { game: "World of Warcraft", version: "1.0", author: "plinth" }
pages:
  - id: main
    components:
      - { id: map, position: { row: 0, col: 0 }, keys: "m", label: "Map" }
sidebar: { default_side: right, components: [] }
"#;

const SHIFT: u16 = 42;
const CTRL: u16 = 29;
const W: u16 = 17;
const Q: u16 = 16;
const F: u16 = 33;
const ONE: u16 = 2;
const TWO: u16 = 3;
const FIVE: u16 = 6;

fn down(code: u16) -> KeyEvent {
    KeyEvent::down(ScanCode(code))
}

fn up(code: u16) -> KeyEvent {
    KeyEvent::up(ScanCode(code))
}

fn tap(code: u16) -> Vec<KeyEvent> {
    vec![down(code), up(code)]
}

/// The waits inside a press: none, or each one until the test says.
enum TestClock {
    Quick,
    /// It says it waits, and goes on when it is told.
    ByHand(Sender<()>, Mutex<Receiver<()>>),
}

impl Clock for TestClock {
    fn sleep(&self, _dur: Duration) {
        if let Self::ByHand(waits, go) = self {
            let _ = waits.send(());
            let _ = go.lock().unwrap().recv_timeout(FakeKeyboard::PATIENCE);
        }
    }
}

type TestPanel =
    Panel<HubSender<FakeKeyboard>, StaticKeybindProvider, TestClock, Box<dyn ConfigStore + Send>>;

/// One of the two, with what the application gives each.
struct Side {
    panel: Mutex<TestPanel>,
    gate: PressGate,
}

impl Side {
    fn new(keyboard: &FakeKeyboard, hub: &Arc<KeyHub<FakeKeyboard>>, id: PanelId) -> Self {
        Self::with_clock(keyboard, hub, id, TestClock::Quick)
    }

    fn with_clock(
        keyboard: &FakeKeyboard,
        hub: &Arc<KeyHub<FakeKeyboard>>,
        id: PanelId,
        clock: TestClock,
    ) -> Self {
        let sender = hub.sender(id);
        let mut panel = Panel::new(
            &TemplatePackage::single_file(TEMPLATE),
            StaticKeybindProvider::demo(),
            sender.clone(),
            clock,
            Box::new(InMemoryConfigStore::default()) as Box<dyn ConfigStore + Send>,
            PANEL_SIZE,
        )
        .expect("the template loads");
        let (failed, _) = mpsc::channel();
        panel.set_background(Arc::new(ThreadBackground::new(
            move || sender.clone(),
            failed,
            Arc::new(|| {}),
        )));
        panel.set_key_state(Arc::new(keyboard.clone()) as Arc<dyn KeyStateReader>);
        Self {
            panel: Mutex::new(panel),
            gate: PressGate::new(),
        }
    }

    /// The answer to `gesture` on `id`, as the command gives it.
    fn answer(&self, id: &str, gesture: Gesture) -> Option<Answer> {
        // A press that runs has the panel, so the view is asked for without it.
        let view_key = match self.panel.try_lock() {
            Ok(panel) => panel.render().view.key,
            Err(_) => String::new(),
        };
        let press = ButtonInput::Press {
            component_id: id,
            view_key: &view_key,
            touch: false,
            gesture,
            confirmed: false,
        };
        self.panel.try_lock().map(|mut p| p.mark_seen()).ok();
        answer_button(&self.panel, &self.gate, press, UiLanguage::English).expect("it is pressed")
    }

    fn press(&self, id: &str) {
        self.answer(id, Gesture::Tap).expect("it is not dropped");
    }

    /// The same, with why the panel says it was not done.
    fn try_press(&self, id: &str) -> Result<(), String> {
        let mut panel = self.panel.lock().unwrap();
        let seen = panel.render().view.key;
        let pressed = panel.press(id, &seen, false, Gesture::Tap);
        pressed.map(drop).map_err(|e| e.to_string())
    }

    fn next_page(&self) {
        let mut panel = self.panel.lock().unwrap();
        panel.answer_navigate(&NavIntentDto::NextPage).unwrap();
    }

    fn page(&self) -> usize {
        self.panel.lock().unwrap().render().view.location.page_index
    }

    fn locked(&self) -> bool {
        self.panel.lock().unwrap().is_locked()
    }

    fn label(&self, id: &str) -> Option<String> {
        let view = self.panel.lock().unwrap().render().view;
        let button = view.page.components.iter().find(|c| c.id == id);
        button.expect("it is on screen").label.clone()
    }

    /// The buttons of the page that keep something running.
    fn running(&self) -> Vec<String> {
        let view = self.panel.lock().unwrap().render().view;
        let components = view.page.components.iter();
        components
            .filter(|c| c.active.is_some())
            .map(|c| c.id.clone())
            .collect()
    }

    fn background(&self) -> Arc<dyn Background> {
        self.panel.lock().unwrap().background()
    }
}

/// The panel of this computer and that of a device, with one keyboard.
struct Two {
    keyboard: FakeKeyboard,
    a: Side,
    b: Side,
}

fn device() -> PanelId {
    PanelId::Device(DeviceId::new(&"0a".repeat(16)).unwrap())
}

fn two() -> Two {
    let keyboard = FakeKeyboard::new();
    let hub = KeyHub::new(keyboard.clone());
    Two {
        a: Side::new(&keyboard, &hub, PanelId::Screen),
        b: Side::new(&keyboard, &hub, device()),
        keyboard,
    }
}

/// Two whose first one waits by hand: with it, what says it waits and what
/// tells it to go on.
fn two_by_hand() -> (Two, Receiver<()>, Sender<()>) {
    let keyboard = FakeKeyboard::new();
    let hub = KeyHub::new(keyboard.clone());
    let (say, waits) = mpsc::channel();
    let (go, goes) = mpsc::channel();
    let clock = TestClock::ByHand(say, Mutex::new(goes));
    let two = Two {
        a: Side::with_clock(&keyboard, &hub, PanelId::Screen, clock),
        b: Side::new(&keyboard, &hub, device()),
        keyboard,
    };
    (two, waits, go)
}

impl Two {
    /// Waits for a tap of `key` that comes after this.
    fn until_a_round_of(&self, key: u16) {
        self.keyboard.take();
        self.keyboard.until("a round of the loop", |sent| {
            sent.iter().flatten().any(|event| *event == down(key))
        });
    }

    /// Nothing is sent any more. A round on its way may still go out.
    fn is_quiet(&self) -> bool {
        (0..3).any(|_| {
            self.keyboard.take();
            let sent = |sent: &[Vec<KeyEvent>]| !sent.is_empty();
            !self.keyboard.within(Duration::from_millis(150), sent)
        })
    }
}

// --- Each is its own ---

#[test]
fn the_same_loop_runs_in_both() {
    let two = two();
    two.a.press("farm");
    two.b.press("farm");
    assert_eq!(two.a.running(), ["farm"]);
    assert_eq!(two.b.running(), ["farm"]);
    two.until_a_round_of(F);

    // One stops, and that of the other goes on.
    two.a.press("farm");
    two.a.background().stop_all();
    assert!(two.a.running().is_empty());
    assert_eq!(two.b.running(), ["farm"]);
    two.until_a_round_of(F);
    two.until_a_round_of(F);

    two.b.press("farm");
    assert!(two.is_quiet());
    assert!(two.keyboard.down().is_empty());
}

#[test]
fn each_has_its_page_and_its_toggles() {
    let two = two();
    two.a.next_page();
    assert_eq!((two.a.page(), two.b.page()), (1, 0));

    two.a.press("mode");
    two.b.next_page();
    assert_eq!(two.a.label("mode").as_deref(), Some("On"));
    assert_eq!(two.b.label("mode").as_deref(), Some("Off"));
    two.b.press("mode");
    two.a.press("mode");
    assert_eq!(two.a.label("mode").as_deref(), Some("Off"));
    assert_eq!(two.b.label("mode").as_deref(), Some("On"));
}

#[test]
fn the_lock_of_one_is_not_the_others() {
    let two = two();
    two.b.press("walk");
    two.b.press("farm");
    two.a.press("aim");

    two.a.press("lock");
    assert!(two.a.locked());
    assert!(!two.b.locked());
    // The lock lets go of what its own panel had.
    assert!(two.a.running().is_empty());
    assert_eq!(two.b.running(), ["walk", "farm"]);
    assert!(two.keyboard.down().contains(&W));
    assert!(!two.keyboard.down().contains(&Q));
    two.until_a_round_of(F);

    two.b.press("farm");
    two.b.press("walk");
    two.b.background().stop_all();
    assert!(two.keyboard.down().is_empty());
}

#[test]
fn a_blocking_press_blocks_its_own_panel() {
    let (two, waits, go) = two_by_hand();
    thread::scope(|scope| {
        // 1, and it waits for its 2.
        let pace = scope.spawn(|| two.a.answer("pace", Gesture::Tap).is_some());
        waits
            .recv_timeout(FakeKeyboard::PATIENCE)
            .expect("the press waits");
        let shut = (two.a.gate.is_shut(), two.b.gate.is_shut());

        // Another on its panel is dropped at once, and one on the other goes.
        let dropped = two.a.answer("mark", Gesture::Tap).is_none();
        two.b.press("mark");
        let meanwhile = two.keyboard.batches();
        let _ = go.send(());

        assert!(pace.join().unwrap(), "it was pressed");
        assert_eq!(shut, (true, false));
        assert!(dropped);
        assert_eq!(meanwhile, [tap(ONE), tap(FIVE)]);
    });
    // Nor does the one dropped go out later.
    assert_eq!(two.keyboard.batches(), [tap(ONE), tap(FIVE), tap(TWO)]);
    assert!(!two.a.gate.is_shut());
}

#[test]
fn both_read_the_same_cpu() {
    let system = Arc::new(FakeReadings::new());
    let round = Arc::new(RoundReadings::new(
        Arc::clone(&system) as Arc<dyn SystemReadings>
    ));
    let two = two();
    let start = Instant::now();
    for side in [&two.a, &two.b] {
        let mut panel = side.panel.lock().unwrap();
        panel.set_readings(Arc::clone(&round) as Arc<dyn SystemReadings>);
        drop(panel);
        side.next_page();
    }

    for (n, load) in [40, 70].into_iter().enumerate() {
        round.new_round();
        system.set_cpu_load(Ok(Some(load)));
        let now = start + Duration::from_secs(10 * n as u64);
        read_once(&two.a.panel, now, || {});
        // Asked again, it would say that no time went by.
        system.set_cpu_load(Ok(None));
        read_once(&two.b.panel, now, || {});
        assert_eq!(system.cpu_load_calls(), n + 1);
        for side in [&two.a, &two.b] {
            assert_eq!(side.label("cpu"), Some(load.to_string()));
        }
    }
}

// --- One keyboard ---

#[test]
fn the_same_button_in_both_goes_up_with_the_last() {
    for first_out in ["a", "b"] {
        let two = two();
        let (first, last) = match first_out {
            "a" => (&two.a, &two.b),
            _ => (&two.b, &two.a),
        };
        two.a.press("run");
        two.b.press("run");
        assert_eq!(two.keyboard.down(), [W, SHIFT]);
        two.keyboard.take();

        first.press("run");
        assert!(first.running().is_empty(), "{first_out}");
        assert_eq!(last.running(), ["run"], "{first_out}");
        assert!(two.keyboard.take().is_empty(), "{first_out}");
        last.press("run");
        assert_eq!(two.keyboard.take(), [[up(W)], [up(SHIFT)]], "{first_out}");
    }
}

#[test]
fn a_loop_and_a_repeat_do_not_lift_what_the_other_holds() {
    for (id, gesture) in [("spin", Gesture::Tap), ("push", Gesture::Down)] {
        let two = two();
        two.a.press("walk");
        two.b.answer(id, gesture).expect("it is not dropped");
        two.until_a_round_of(W);
        two.until_a_round_of(W);
        let sent = two.keyboard.take().concat();
        assert!(!sent.contains(&up(W)), "{id}: {sent:?}");

        // It stops, and W is still down.
        let release = ButtonInput::Release { component_id: id };
        if gesture == Gesture::Down {
            answer_button(&two.b.panel, &two.b.gate, release, UiLanguage::English).unwrap();
        } else {
            two.b.press(id);
        }
        assert!(two.is_quiet(), "{id}");
        assert_eq!(two.keyboard.down(), [W], "{id}");
        assert_eq!(two.a.running(), ["walk"], "{id}");
        two.a.press("walk");
        assert!(two.keyboard.down().is_empty(), "{id}");
    }
}

/// Ctrl + 1 in one, and 5 in the other as soon as Ctrl is down.
#[test]
fn a_chord_is_not_mixed_with_a_tap_on_the_other() {
    let whole = (0..20).any(|_| {
        let (two, waits, go) = two_by_hand();
        thread::scope(|scope| {
            let opened = Instant::now();
            scope.spawn(|| two.a.press("cast"));
            waits
                .recv_timeout(FakeKeyboard::PATIENCE)
                .expect("ctrl is down");
            scope.spawn(|| two.b.press("mark"));
            let early = two
                .keyboard
                .within(Duration::from_millis(40), |sent| sent.len() > 1);
            // After Ctrl goes down, after 1 does and after 1 goes up.
            for _ in 0..3 {
                let _ = go.send(());
            }
            two.keyboard
                .until("both go out", |sent| sent.concat().len() == 6);
            if opened.elapsed() >= CHORD_WAIT {
                // Too slow to tell: over it is a key that is held.
                return false;
            }
            assert!(!early, "5 went out with ctrl down");
            let expected = [
                down(CTRL),
                down(ONE),
                up(ONE),
                up(CTRL),
                down(FIVE),
                up(FIVE),
            ];
            assert_eq!(two.keyboard.batches().concat(), expected);
            true
        })
    });
    assert!(whole, "never quick enough to tell");
}

#[test]
fn a_key_let_go_by_hand_is_let_go_in_both() {
    let two = two();
    two.a.press("run");
    two.b.press("run");
    two.keyboard.take();
    two.keyboard.lift(ScanCode(W));

    // Two looks of the thread that watches them, as it takes to be sure.
    let look = || [&two.a, &two.b].map(|side| watch_once(&side.panel, || {}));
    assert_eq!(look(), [true, true]);
    assert_eq!(look(), [false, false]);
    assert!(two.a.running().is_empty());
    assert!(two.b.running().is_empty());
    // W is up already. Shift goes up once, with the last one.
    assert_eq!(two.keyboard.take(), [[up(SHIFT)]]);

    // W is nobody's: the next one to hold it lets it go.
    two.a.press("walk");
    two.a.press("walk");
    assert_eq!(two.keyboard.take(), [[down(W)], [up(W)]]);
    assert!(two.keyboard.down().is_empty());
}

#[test]
fn a_button_that_does_not_stop_on_its_key_stays_on() {
    let two = two();
    two.a.press("walk");
    two.b.press("stay");
    two.keyboard.lift(ScanCode(W));
    two.keyboard.take();
    for _ in 0..3 {
        for side in [&two.a, &two.b] {
            watch_once(&side.panel, || {});
        }
    }
    assert!(two.a.running().is_empty());
    assert_eq!(two.b.running(), ["stay"]);
    assert!(two.keyboard.take().is_empty());

    // The other may use it meanwhile, and `stay` still has it.
    two.a.press("walk");
    two.a.press("walk");
    assert_eq!(two.keyboard.take(), [[down(W)]]);
    two.b.press("stay");
    assert_eq!(two.keyboard.take(), [[up(W)]]);
    assert!(two.keyboard.down().is_empty());
}

/// However a panel lets go of everything, only what was its own goes up, and
/// not what the other has too.
#[test]
fn letting_everything_go_leaves_what_the_other_has() {
    type Act = fn(&Side);
    let ways: [(&str, Act); 4] = [
        ("Plinth ends", |side| release_on_exit(&side.panel)),
        ("the lock", |side| side.press("lock")),
        ("another template", |side| {
            let mut panel = side.panel.lock().unwrap();
            panel
                .switch_template("other.yaml", &TemplatePackage::single_file(OTHER))
                .unwrap();
        }),
        ("the panel taken off this computer", |side| {
            side.panel.lock().unwrap().set_on_screen(false);
        }),
    ];
    for (way, let_go) in ways {
        let two = two();
        two.b.press("walk");
        for id in ["farm", "aim", "run"] {
            two.a.press(id);
        }
        assert_eq!(two.a.running(), ["run", "aim", "farm"], "{way}");
        two.until_a_round_of(F);
        two.keyboard.take();

        let_go(&two.a);

        assert!(two.a.running().is_empty(), "{way}");
        let mut ups = two.keyboard.take().concat();
        ups.retain(|event| event.code != ScanCode(F));
        ups.sort_by_key(|event| event.code.0);
        assert_eq!(ups, [up(Q), up(SHIFT)], "{way}");
        assert!(two.is_quiet(), "{way}: its loop goes on");
        assert_eq!(two.keyboard.down(), [W], "{way}");
        assert_eq!(two.b.running(), ["walk"], "{way}");

        two.b.press("walk");
        assert_eq!(two.keyboard.take(), [[up(W)]], "{way}");
        assert!(two.keyboard.down().is_empty(), "{way}");
    }
}

/// Taken off this computer, its panel is unlocked, and that of the device is not.
#[test]
fn taking_one_off_unlocks_it_alone() {
    let two = two();
    two.a.press("lock");
    two.b.press("lock");
    two.a.panel.lock().unwrap().set_on_screen(false);
    assert_eq!((two.a.locked(), two.b.locked()), (false, true));
}

/// A key the system does not let go is not left down: the panel has forgotten
/// it, and it goes up with the next thing the panel does.
#[test]
fn a_key_that_was_refused_goes_up_with_the_next_press() {
    let two = two();
    two.b.press("aim");
    let let_go = |side: &Side| {
        two.keyboard.refuse_next(0);
        let mut panel = side.panel.lock().unwrap();
        let seen = panel.render().view.key;
        assert!(panel.press("run", &seen, false, Gesture::Tap).is_err());
    };

    // Its key is refused: it goes up before its modifier does.
    two.a.press("run");
    two.keyboard.take();
    let_go(&two.a);
    assert!(two.a.running().is_empty());
    assert_eq!(two.keyboard.take(), [[up(W)], [up(SHIFT)]]);

    // A single key, with the next press of its panel.
    let walk = |side: &Side| {
        let mut panel = side.panel.lock().unwrap();
        let seen = panel.render().view.key;
        panel.press("walk", &seen, false, Gesture::Tap).is_ok()
    };
    assert!(walk(&two.a));
    two.keyboard.refuse_next(0);
    assert!(!walk(&two.a));
    two.keyboard.take();
    two.b.press("mark");
    assert_eq!(two.keyboard.take(), [tap(FIVE)]);
    two.a.press("mark");
    assert_eq!(two.keyboard.take(), [vec![up(W)], tap(FIVE)]);

    // Or as it lets go of everything, with nothing running.
    assert!(walk(&two.a));
    two.keyboard.refuse_next(0);
    assert!(!walk(&two.a));
    two.keyboard.take();
    two.a.panel.lock().unwrap().release_all();
    assert_eq!(two.keyboard.take(), [[up(W)]]);
    assert_eq!(two.keyboard.down(), [Q]);
    assert_eq!(two.b.running(), ["aim"]);
}

/// A template that is edited, becomes a folder, is put from the window or gives
/// way to another once it is deleted lets go of what its own panel had, and of
/// nothing the other has.
#[test]
fn another_template_on_one_lets_go_of_its_own_alone() {
    type Change = fn(&mut TestPanel, &TemplatePackage);
    let changes: [(&str, Change); 4] = [
        ("edited", |panel, package| {
            panel.put_edited(package).unwrap();
        }),
        ("a copy", |panel, package| {
            panel
                .take_copy(Some("mine.yaml"), "mine/", package, false)
                .unwrap();
        }),
        ("put", |panel, package| {
            panel.switch_template("other.yaml", package).unwrap();
        }),
        ("deleted", |panel, package| {
            panel.forget_template("mine.yaml");
            panel
                .show_for_display(PANEL_SIZE, Some("builtin:desktop/"), package)
                .unwrap();
        }),
    ];
    for (how, change) in changes {
        let two = two();
        let mine = TemplatePackage::single_file(TEMPLATE);
        for side in [&two.a, &two.b] {
            let mut panel = side.panel.lock().unwrap();
            panel.switch_template("mine.yaml", &mine).unwrap();
        }
        two.a.press("walk");
        two.a.press("aim");
        two.a.press("farm");
        two.b.press("walk");
        two.until_a_round_of(F);

        change(
            &mut two.a.panel.lock().unwrap(),
            &TemplatePackage::single_file(OTHER),
        );

        two.a.background().stop_all();
        assert!(two.is_quiet(), "{how}: the loop goes on");
        assert_eq!(two.keyboard.down(), [W], "{how}");
        assert_eq!(two.b.running(), ["walk"], "{how}");
        two.b.press("walk");
        assert!(two.keyboard.down().is_empty(), "{how}");
    }
}

// --- A key one could not let go ---

/// The panel that could not let W go has forgotten it. The other holds it and
/// lets it go, or loops it: it goes up, and not when the first one does something.
#[test]
fn a_key_one_could_not_let_go_does_not_stay_down_for_the_other() {
    for id in ["walk", "spin"] {
        let two = two();
        two.a.press("walk");
        two.keyboard.refuse_next(0);
        assert!(two.a.try_press("walk").is_err());
        assert_eq!(two.keyboard.down(), [W], "{id}");

        two.b.press(id);
        if id == "spin" {
            two.until_a_round_of(W);
        }
        two.b.press(id);
        two.b.background().stop_all();
        assert!(two.keyboard.down().is_empty(), "{id}: W is stuck");
    }
}

/// The lock is on, so it is not told that it was not put: what was refused is a
/// key of before, which is tried again later.
#[test]
fn the_lock_does_not_answer_for_a_key_of_before() {
    let two = two();
    two.a.press("walk");
    two.keyboard.refuse_next(0);
    assert!(two.a.try_press("walk").is_err());

    // As the press begins, and once more with the lock on.
    two.keyboard.refuse_all(2);
    let answer = two.a.try_press("lock");
    assert_eq!(two.keyboard.refusals_left(), 0);
    assert!(two.a.locked());
    assert_eq!(answer, Ok(()));

    assert_eq!(two.keyboard.down(), [W]);
    two.a.press("lock");
    assert!(two.keyboard.down().is_empty());
}

/// A keyboard on which the user lets W go, and the other panel taps it, right after
/// the second time this one is asked.
struct TapsMeanwhile {
    keyboard: FakeKeyboard,
    other: Mutex<HubSender<FakeKeyboard>>,
    asked: Mutex<usize>,
}

impl KeyStateReader for TapsMeanwhile {
    fn is_down(&self, key: ScanCode) -> bool {
        let mut asked = self.asked.lock().unwrap();
        *asked += 1;
        let down = self.keyboard.is_down(key);
        if *asked == 2 {
            self.other.lock().unwrap().emit(&tap(key.0)).unwrap();
        }
        down
    }
}

#[test]
fn a_tap_between_the_look_and_the_forgetting_leaves_nothing_down() {
    let keyboard = FakeKeyboard::new();
    let hub = KeyHub::new(keyboard.clone());
    let a = Side::new(&keyboard, &hub, PanelId::Screen);
    let reader = Arc::new(TapsMeanwhile {
        keyboard: keyboard.clone(),
        other: Mutex::new(hub.sender(device())),
        asked: Mutex::new(0),
    });
    let of_panel = Arc::clone(&reader) as Arc<dyn KeyStateReader>;
    a.panel.lock().unwrap().set_key_state(of_panel);
    a.press("walk");
    keyboard.lift(ScanCode(W));

    assert!(watch_once(&a.panel, || {}));
    assert!(!watch_once(&a.panel, || {}));

    assert_eq!(*reader.asked.lock().unwrap(), 2);
    assert!(a.running().is_empty());
    assert!(keyboard.down().is_empty(), "W is down, and nobody has it");
    assert_eq!(keyboard.batches(), [[down(W)], [down(W)], [up(W)]]);
}

// --- The template of a device, with its keys ---

/// The folders of a test, which go away with it: `game.yaml` is [`OTHER`] and
/// `own.yaml` is [`TEMPLATE`].
struct Folders(PathBuf, TemplateFolders);

impl Folders {
    fn new(test: &str) -> Self {
        let name = format!("plinth-two-panels-{test}-{}", std::process::id());
        let root = std::env::temp_dir().join(name);
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("user")).unwrap();
        std::fs::write(root.join("user/game.yaml"), OTHER).unwrap();
        std::fs::write(root.join("user/own.yaml"), TEMPLATE).unwrap();
        let folders = TemplateFolders {
            builtin: TemplateDir::new(root.join("builtin")),
            user: TemplateDir::new(root.join("user")),
        };
        Self(root, folders)
    }
}

impl Drop for Folders {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn following() -> DevicePrefs {
    DevicePrefs {
        template: Some("own.yaml".into()),
        follows_apps: true,
        sidebar_side: SidebarSide::Right,
        upright_bar: UprightBar::Bottom,
        layout: Layout::Fill,
        key_size: KeySize::Small,
        motion: Motion::System,
    }
}

/// Into the game and out of it, what the device had down goes up, and its loop
/// stops; what the panel of this computer has, also the same key, stays.
#[test]
fn a_device_that_changes_with_the_game_lets_go_of_its_own_alone() {
    let folders = Folders::new("held");
    let two = two();
    let own = TemplatePackage::single_file(TEMPLATE);
    let device = |f: &dyn Fn(&mut TestPanel)| f(&mut two.b.panel.lock().unwrap());
    device(&|panel| panel.switch_template("own.yaml", &own).unwrap());
    two.a.press("walk");
    for id in ["run", "aim", "farm"] {
        two.b.press(id);
    }
    two.until_a_round_of(F);

    device(&|panel| {
        // It does not follow them: it goes on.
        let stays = DevicePrefs {
            follows_apps: false,
            ..following()
        };
        assert!(!settle_device(&folders.1, Some("game.yaml"), &stays, panel));
    });
    assert_eq!(two.b.running(), ["run", "aim", "farm"]);
    device(&|panel| {
        let owner = Some("game.yaml");
        assert!(settle_device(&folders.1, owner, &following(), panel));
        assert_eq!(panel.template_name(), owner);
        assert!(!settle_device(&folders.1, owner, &following(), panel));
    });

    two.b.background().stop_all();
    assert!(two.is_quiet(), "its loop goes on");
    assert_eq!(two.keyboard.down(), [W]);
    assert_eq!(two.a.running(), ["walk"]);
    device(&|panel| {
        assert!(settle_device(&folders.1, None, &following(), panel));
        assert_eq!(panel.template_name(), Some("own.yaml"));
    });
    assert!(two.b.running().is_empty(), "nothing that ran starts again");
    two.a.press("walk");
    assert!(two.keyboard.down().is_empty());
}

/// The game comes in the middle of a chord of the device: it goes whole, and only
/// then the template changes.
#[test]
fn a_press_that_runs_ends_before_its_template_changes() {
    let folders = Folders::new("macro");
    let (two, waits, go) = two_by_hand();
    let own = TemplatePackage::single_file(TEMPLATE);
    let mut panel = two.a.panel.lock().unwrap();
    panel.switch_template("own.yaml", &own).unwrap();
    drop(panel);
    two.b.press("walk");
    two.keyboard.take();
    thread::scope(|scope| {
        let cast = scope.spawn(|| two.a.press("cast"));
        waits
            .recv_timeout(FakeKeyboard::PATIENCE)
            .expect("ctrl is down");
        let settle = scope.spawn(|| {
            let mut panel = two.a.panel.lock().unwrap();
            settle_device(&folders.1, Some("game.yaml"), &following(), &mut panel)
        });
        for _ in 0..3 {
            let _ = go.send(());
        }
        cast.join().unwrap();
        assert!(settle.join().unwrap(), "it changed");
    });
    let sent = two.keyboard.take().concat();
    assert_eq!(sent, [down(CTRL), down(ONE), up(ONE), up(CTRL)]);
    assert_eq!(two.keyboard.down(), [W]);
    assert_eq!(two.b.running(), ["walk"]);
}
