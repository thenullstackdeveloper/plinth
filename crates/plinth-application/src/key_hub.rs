//! The only one that sends keys. Every panel, and every loop of its buttons,
//! sends through it, so a key two of them hold goes up with the last one, and
//! the keys of one do not land inside a chord of another.

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use plinth_domain::ScanCode;

use crate::devices::PanelId;
use crate::ports::{InputError, InputSender, KeyEvent, KeyValue};

/// The longest the others wait for a chord to end. A modifier down for longer
/// is a key somebody holds.
pub const CHORD_WAIT: Duration = Duration::from_millis(200);

/// The keys that open a chord: control, shift, alt and the Windows key, of
/// both sides.
pub const MODIFIERS: [ScanCode; 8] = [
    ScanCode(29),
    ScanCode(42),
    ScanCode(54),
    ScanCode(56),
    ScanCode(97),
    ScanCode(100),
    ScanCode(125),
    ScanCode(126),
];

/// How a panel has a key that is down.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Hold {
    /// It wants it down.
    Wanted,
    /// It takes it for up, and the system did not let it go: to be retried.
    Owed,
}

/// By the code of the key.
type Keys = BTreeMap<u16, Hold>;

/// A panel between the first of its modifiers going down and the last going up.
#[derive(Debug)]
struct Chord {
    owner: PanelId,
    modifiers: BTreeSet<u16>,
    opened: Instant,
}

struct State<I> {
    input: I,
    /// The keys each panel has down; none for one that has nothing.
    panels: BTreeMap<PanelId, Keys>,
    chord: Option<Chord>,
    /// The keys an up of was kept back since they last went up, because another
    /// panel wanted them down.
    kept_back: BTreeSet<u16>,
    /// The sends that wait for their turn, by their ticket, the first to come
    /// first. One taken out of here by another is not to be sent.
    waiting: VecDeque<(u64, PanelId)>,
    next_ticket: u64,
}

/// Who has each key down, and what sends them.
///
/// The system is sent to with the lock taken, so what is noted down is in the
/// order it was sent. Nobody sleeps with it: a wait for a chord lets it go.
pub struct KeyHub<I> {
    state: Mutex<State<I>>,
    /// A chord ended, or the queue moved on.
    moved: Condvar,
}

impl<I: InputSender> KeyHub<I> {
    pub fn new(input: I) -> Arc<Self> {
        Arc::new(Self {
            state: Mutex::new(State {
                input,
                panels: BTreeMap::new(),
                chord: None,
                kept_back: BTreeSet::new(),
                waiting: VecDeque::new(),
                next_ticket: 0,
            }),
            moved: Condvar::new(),
        })
    }

    /// What the panel `owner` sends its keys through.
    pub fn sender(self: &Arc<Self>, owner: PanelId) -> HubSender<I> {
        HubSender {
            hub: Arc::clone(self),
            owner,
        }
    }

    /// `owner` is no longer there: what only it had down goes up, now, without
    /// waiting for a chord of another, and what it had waiting is not sent. A
    /// key that does not go up is still its own, to call this again. What it
    /// sends afterwards goes out as ever, so its loops are stopped before.
    pub fn gone(&self, owner: &PanelId) -> Result<(), InputError> {
        let mut turn = self.now();
        turn.state.waiting.retain(|(_, waits)| waits != owner);
        // Those just taken out are not in the queue the turn wakes.
        self.moved.notify_all();
        let keys = turn.state.ups_of(owner, |_| true);
        turn.state.send(owner, &keys)
    }

    /// Tries again, in every panel, the keys that were to go up and the system
    /// did not take: with the session locked it takes none. What does not go up
    /// now either keeps no other from being tried; the first error is given.
    pub fn retry_all(&self) -> Result<(), InputError> {
        let mut turn = self.now();
        let owners: Vec<PanelId> = turn.state.panels.keys().cloned().collect();
        let mut first = Ok(());
        for owner in owners {
            // Each on its own: a batch that is refused stops at the first.
            for up in turn.state.ups_of(&owner, |hold| hold == Hold::Owed) {
                first = first.and(turn.state.send(&owner, &[up]));
            }
        }
        first
    }

    fn state(&self) -> MutexGuard<'_, State<I>> {
        // A send that panicked left it whole: see `State::send`.
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The state as it is, for what does not wait.
    fn now(&self) -> Turn<'_, I> {
        Turn {
            state: self.state(),
            moved: &self.moved,
        }
    }

    /// The state once `owner` may send: at once, unless another has a chord
    /// open or came before and still waits. `None` if `owner` went meanwhile.
    fn turn(&self, owner: &PanelId) -> Option<Turn<'_, I>> {
        let mut state = self.state();
        state.end_old_chord();
        if !state.may_send(owner, None) {
            let ticket = state.next_ticket;
            state.next_ticket += 1;
            state.waiting.push_back((ticket, owner.clone()));
            loop {
                let left = match &state.chord {
                    Some(chord) => CHORD_WAIT.saturating_sub(chord.opened.elapsed()),
                    None => CHORD_WAIT,
                };
                let woken = self.moved.wait_timeout(state, left);
                state = woken.unwrap_or_else(PoisonError::into_inner).0;
                state.end_old_chord();
                let place = state.waiting.iter().position(|(n, _)| *n == ticket)?;
                if state.may_send(owner, Some(ticket)) {
                    state.waiting.remove(place);
                    break;
                }
            }
        }
        Some(Turn {
            state,
            moved: &self.moved,
        })
    }
}

/// The state, taken to change it. Let go, also by a panic, it wakes those that
/// wait: what it did may let one of them go on.
struct Turn<'a, I> {
    state: MutexGuard<'a, State<I>>,
    moved: &'a Condvar,
}

impl<I> Drop for Turn<'_, I> {
    fn drop(&mut self) {
        if !self.state.waiting.is_empty() {
            self.moved.notify_all();
        }
    }
}

impl<I> State<I> {
    /// A chord that has lasted too long is one no more: its modifiers are held.
    fn end_old_chord(&mut self) {
        let is_old = |chord: &Chord| chord.opened.elapsed() >= CHORD_WAIT;
        if self.chord.as_ref().is_some_and(is_old) {
            self.chord = None;
        }
    }

    /// Whether `owner` may send now, waiting with `ticket` or just come. In
    /// their order, so one chord after another of a panel keeps nobody out.
    fn may_send(&self, owner: &PanelId, ticket: Option<u64>) -> bool {
        match &self.chord {
            Some(chord) => chord.owner == *owner,
            None => match self.waiting.front() {
                Some((first, _)) => ticket == Some(*first),
                None => true,
            },
        }
    }

    /// The ups of the keys `owner` has in a way that `which` takes: the modifiers
    /// last, as a chord is let go.
    fn ups_of(&self, owner: &PanelId, which: impl Fn(Hold) -> bool) -> Vec<KeyEvent> {
        let keys = self.panels.get(owner).into_iter().flatten();
        let mut ups: Vec<KeyEvent> = keys
            .filter(|(_, hold)| which(**hold))
            .map(|(key, _)| KeyEvent::up(ScanCode(*key)))
            .collect();
        ups.sort_by_key(|event| MODIFIERS.contains(&event.code));
        ups
    }

    /// Whether a panel other than `owner` wants `key` down. One that could not
    /// let it go does not.
    fn another_wants(&self, key: u16, owner: &PanelId) -> bool {
        self.panels
            .iter()
            .any(|(other, keys)| other != owner && keys.get(&key) == Some(&Hold::Wanted))
    }

    /// Whether `event` lets go a key another panel wants down: it is not sent.
    fn is_kept_down(&self, event: &KeyEvent, owner: &PanelId) -> bool {
        event.value == KeyValue::Up && self.another_wants(event.code.0, owner)
    }

    /// The system let `key` go: nobody owes it any more.
    fn went_up(&mut self, key: u16) {
        self.kept_back.remove(&key);
        let settled = |(owner, keys): (&PanelId, &Keys)| {
            (keys.get(&key) == Some(&Hold::Owed)).then(|| owner.clone())
        };
        let settled: Vec<PanelId> = self.panels.iter().filter_map(settled).collect();
        for owner in settled {
            let mut keys = self.panels.get(&owner).cloned().unwrap_or_default();
            keys.remove(&key);
            self.set_keys(&owner, keys);
            self.end_modifier(&owner, key);
        }
    }

    fn set_keys(&mut self, owner: &PanelId, keys: Keys) {
        if keys.is_empty() {
            self.panels.remove(owner);
        } else {
            self.panels.insert(owner.clone(), keys);
        }
    }

    /// `key` is up for `owner`, or it no longer wants it down: its chord, if it
    /// was the last modifier of it, ends.
    fn end_modifier(&mut self, owner: &PanelId, key: u16) {
        if let Some(chord) = self.chord.as_mut().filter(|c| c.owner == *owner) {
            chord.modifiers.remove(&key);
            if chord.modifiers.is_empty() {
                self.chord = None;
            }
        }
    }
}

impl<I: InputSender> State<I> {
    /// Sends the `events` of `owner` but the ups of what another has, and notes
    /// down what the system took.
    fn send(&mut self, owner: &PanelId, events: &[KeyEvent]) -> Result<(), InputError> {
        let sent: Vec<KeyEvent> = events
            .iter()
            .filter(|event| !self.is_kept_down(event, owner))
            .copied()
            .collect();
        let before = self.panels.get(owner).cloned().unwrap_or_default();
        let answer = if sent.is_empty() {
            Ok(())
        } else {
            // If the system's sender panics, nobody knows what it took: this
            // stays, so everything that may be down is somebody's.
            let mut unknown = before.clone();
            for event in &sent {
                match event.value {
                    KeyValue::Down => unknown.entry(event.code.0).or_insert(Hold::Owed),
                    KeyValue::Up => match unknown.get_mut(&event.code.0) {
                        Some(hold) => {
                            *hold = Hold::Owed;
                            hold
                        }
                        None => continue,
                    },
                };
            }
            self.set_keys(owner, unknown);
            self.input.emit(&sent)
        };

        let mut taken = match &answer {
            Ok(()) => sent.len(),
            Err(InputError::Refused { sent, .. }) => *sent,
            Err(_) => 0,
        };
        let mut keys = before;
        for event in events {
            // A key kept down is let go all the same: it is of the other now.
            let is_kept = self.is_kept_down(event, owner);
            let went = is_kept || {
                let went = taken > 0;
                taken = taken.saturating_sub(1);
                went
            };
            let key = event.code.0;
            match event.value {
                KeyValue::Down if went => {
                    if answer.is_ok() {
                        keys.insert(key, Hold::Wanted);
                    } else {
                        // Its panel is told the batch failed, and will not let
                        // it go: it is to go up.
                        keys.entry(key).or_insert(Hold::Owed);
                    }
                    if MODIFIERS.contains(&event.code) {
                        self.chord
                            .get_or_insert_with(|| Chord {
                                owner: owner.clone(),
                                modifiers: BTreeSet::new(),
                                opened: Instant::now(),
                            })
                            .modifiers
                            .insert(key);
                    }
                }
                KeyValue::Down => {}
                KeyValue::Up if went => {
                    keys.remove(&key);
                    if is_kept {
                        self.kept_back.insert(key);
                    } else {
                        self.went_up(key);
                    }
                    self.end_modifier(owner, key);
                }
                KeyValue::Up => {
                    if let Some(hold) = keys.get_mut(&key) {
                        *hold = Hold::Owed;
                    }
                }
            }
        }
        self.set_keys(owner, keys);
        answer
    }
}

/// The `InputSender` of one panel. Its clones are of the same one.
pub struct HubSender<I> {
    hub: Arc<KeyHub<I>>,
    owner: PanelId,
}

impl<I> Clone for HubSender<I> {
    fn clone(&self) -> Self {
        Self {
            hub: Arc::clone(&self.hub),
            owner: self.owner.clone(),
        }
    }
}

impl<I: InputSender> InputSender for HubSender<I> {
    /// Waits while another panel has a chord open, [`CHORD_WAIT`] at most for
    /// each one ahead. If its panel goes meanwhile, nothing is sent and it fails,
    /// so what it was part of goes no further.
    fn emit(&self, events: &[KeyEvent]) -> Result<(), InputError> {
        if events.is_empty() {
            return Ok(());
        }
        match self.hub.turn(&self.owner) {
            Some(mut turn) => turn.state.send(&self.owner, events),
            None => Err(InputError::System("the panel is gone".into())),
        }
    }

    /// The user let `keys` go. Another panel may have put one down again since
    /// it was looked at, and its up was kept back for this one: with nobody else
    /// that wants it, it goes up now, without waiting for a chord.
    fn forget(&self, keys: &[ScanCode]) {
        let mut turn = self.hub.now();
        let mut left = turn
            .state
            .panels
            .get(&self.owner)
            .cloned()
            .unwrap_or_default();
        let mut ups = Vec::new();
        for key in keys {
            left.remove(&key.0);
            turn.state.end_modifier(&self.owner, key.0);
            if turn.state.kept_back.contains(&key.0) {
                // Its own until it goes up, or is of another that wants it.
                left.insert(key.0, Hold::Owed);
                ups.push(KeyEvent::up(*key));
            }
        }
        turn.state.set_keys(&self.owner, left);
        // One that does not go up is tried again, as any other.
        let _ = turn.state.send(&self.owner, &ups);
    }

    fn retry(&self) -> Result<(), InputError> {
        let owed = |state: &State<I>| state.ups_of(&self.owner, |hold| hold == Hold::Owed);
        // Nearly always there is nothing, and nothing to wait for.
        if owed(&self.hub.state()).is_empty() {
            return Ok(());
        }
        match self.hub.turn(&self.owner) {
            Some(mut turn) => {
                let ups = owed(&turn.state);
                turn.state.send(&self.owner, &ups)
            }
            // What it had went up as it left.
            None => Ok(()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use std::cell::Cell;
    use std::collections::{BTreeMap, BTreeSet};
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::mpsc::{self, Receiver};
    use std::sync::{Mutex, MutexGuard};
    use std::thread;
    use std::time::Instant;

    use crate::devices::DeviceId;
    use crate::ports::KeyValue;
    use crate::testing::FakeKeyboard;

    const CTRL: u16 = 29;
    const SHIFT: u16 = 42;
    const ALT: u16 = 56;
    const W: u16 = 17;
    const Q: u16 = 16;
    const E: u16 = 18;
    const ONE: u16 = 2;
    const FIVE: u16 = 6;

    /// How many times a test that measures starts over, for a machine so busy
    /// that it was late. What is wrong is wrong every time.
    const TRIES: usize = 20;

    fn down(code: u16) -> KeyEvent {
        KeyEvent::down(ScanCode(code))
    }

    fn up(code: u16) -> KeyEvent {
        KeyEvent::up(ScanCode(code))
    }

    fn tap(code: u16) -> Vec<KeyEvent> {
        vec![down(code), up(code)]
    }

    /// The panel of this computer, and those of two devices.
    fn three() -> [PanelId; 3] {
        let device = |n: u8| PanelId::Device(DeviceId::new(&format!("{n:032x}")).unwrap());
        [PanelId::Screen, device(1), device(2)]
    }

    /// Three panels and one keyboard.
    struct Desk {
        keyboard: FakeKeyboard,
        hub: Arc<KeyHub<FakeKeyboard>>,
        ids: [PanelId; 3],
        a: HubSender<FakeKeyboard>,
        b: HubSender<FakeKeyboard>,
        c: HubSender<FakeKeyboard>,
    }

    fn desk() -> Desk {
        let keyboard = FakeKeyboard::new();
        let hub = KeyHub::new(keyboard.clone());
        let ids = three();
        let [a, b, c] = ids.clone().map(|id| hub.sender(id));
        Desk {
            keyboard,
            hub,
            ids,
            a,
            b,
            c,
        }
    }

    impl Desk {
        /// Panel `a` puts `modifier` down, and holds it until it is no longer a
        /// chord: `b` waited for it.
        fn a_holds(&self, modifier: u16) {
            self.a.emit(&[down(modifier)]).unwrap();
            self.b.emit(&tap(E)).unwrap();
            self.keyboard.take();
        }

        /// `b` taps 5 on a thread of its own. It says when it is about to, and
        /// then when it is done.
        fn b_taps_five(&self) -> Receiver<()> {
            let (say, said) = mpsc::channel();
            let b = self.b.clone();
            thread::spawn(move || {
                let _ = say.send(());
                b.emit(&tap(FIVE)).unwrap();
                let _ = say.send(());
            });
            wait_for(&said, "the other one is about to tap");
            said
        }
    }

    fn wait_for<T>(said: &Receiver<T>, what: &str) -> T {
        said.recv_timeout(FakeKeyboard::PATIENCE)
            .unwrap_or_else(|_| panic!("never happened: {what}"))
    }

    /// How long `send` takes, the shortest of a few times it starts over.
    /// Once is enough when it is not longer than half of what a chord is waited for.
    fn at_best(measured: impl Fn() -> Duration) -> Duration {
        let mut best = Duration::MAX;
        for _ in 0..TRIES {
            best = best.min(measured());
            if best < CHORD_WAIT / 2 {
                break;
            }
        }
        best
    }

    fn time_of(send: impl FnOnce()) -> Duration {
        let began = Instant::now();
        send();
        began.elapsed()
    }

    // --- Who has each key ---

    #[test]
    fn the_last_one_lets_the_key_go() {
        for first_out in [0, 1] {
            let desk = desk();
            let mut out = [&desk.a, &desk.b];
            desk.a.emit(&[down(W)]).unwrap();
            desk.b.emit(&[down(W)]).unwrap();
            // Each of them presses it, as it did when it was alone.
            assert_eq!(desk.keyboard.take(), [[down(W)], [down(W)]]);

            if first_out == 1 {
                out.reverse();
            }
            out[0].emit(&[up(W)]).unwrap();
            // Not even a batch with nothing in it.
            assert!(desk.keyboard.take().is_empty(), "{first_out}");
            assert_eq!(desk.keyboard.down(), [W]);
            out[1].emit(&[up(W)]).unwrap();
            assert_eq!(desk.keyboard.take(), [[up(W)]]);
            assert!(desk.keyboard.down().is_empty());
        }
    }

    #[test]
    fn only_the_key_another_has_is_kept_out_of_a_batch() {
        let desk = desk();
        desk.a.emit(&[down(W)]).unwrap();
        desk.keyboard.take();

        // A tap of it, as a round of a loop or of a repeat sends, time and again.
        for _ in 0..3 {
            desk.b.emit(&tap(W)).unwrap();
            assert_eq!(desk.keyboard.take(), [[down(W)]]);
        }
        desk.b.emit(&[down(Q), down(W), down(E)]).unwrap();
        desk.b.emit(&[up(E), up(W), up(Q)]).unwrap();
        assert_eq!(
            desk.keyboard.take(),
            [vec![down(Q), down(W), down(E)], vec![up(E), up(Q)]]
        );
        assert_eq!(desk.keyboard.down(), [W]);
        desk.a.emit(&[up(W)]).unwrap();
        assert!(desk.keyboard.down().is_empty());
    }

    #[test]
    fn one_panel_sends_what_it_sent_before() {
        let sent = [
            tap(ONE),
            vec![down(CTRL), down(SHIFT)],
            vec![down(ONE)],
            vec![up(ONE)],
            vec![up(SHIFT), up(CTRL)],
            // Two of its buttons with the same key: the first that lets go does.
            vec![down(W)],
            vec![down(W)],
            vec![up(W)],
            vec![up(W)],
            // One that was not down.
            vec![up(Q)],
            vec![down(W), down(Q), up(W), up(Q)],
        ];
        let best = at_best(|| {
            let desk = desk();
            // Its loops send through others of the same panel.
            let its_loop = desk.hub.sender(desk.ids[0].clone());
            let took = time_of(|| {
                for (n, batch) in sent.iter().enumerate() {
                    let sender = if n % 2 == 0 { &desk.a } else { &its_loop };
                    sender.emit(batch).unwrap();
                }
            });
            assert_eq!(desk.keyboard.batches(), sent);
            took
        });
        assert!(best < CHORD_WAIT / 2, "it waited for itself: {best:?}");
    }

    #[test]
    fn a_key_forgotten_is_not_stuck() {
        let w = [ScanCode(W)];
        let desk = desk();
        desk.a.emit(&[down(W)]).unwrap();
        desk.b.emit(&[down(W)]).unwrap();
        desk.keyboard.take();

        // One lost it: the other still has it, and is the last one.
        desk.a.forget(&w);
        assert!(desk.keyboard.take().is_empty(), "nothing is sent");
        desk.c.emit(&tap(W)).unwrap();
        assert_eq!(desk.keyboard.take(), [[down(W)]]);
        desk.b.emit(&[up(W)]).unwrap();
        assert_eq!(desk.keyboard.take(), [[up(W)]]);

        // Both lost it: it is nobody's.
        desk.a.emit(&[down(W)]).unwrap();
        desk.b.emit(&[down(W)]).unwrap();
        desk.keyboard.lift(ScanCode(W));
        desk.a.forget(&w);
        desk.b.forget(&w);
        desk.keyboard.take();
        desk.c.emit(&tap(W)).unwrap();
        assert_eq!(desk.keyboard.take(), [tap(W)]);
        assert!(desk.keyboard.down().is_empty());

        // One that did not have it takes it from nobody.
        desk.a.emit(&[down(W)]).unwrap();
        desk.b.forget(&w);
        desk.keyboard.take();
        desk.c.emit(&tap(W)).unwrap();
        assert_eq!(desk.keyboard.take(), [[down(W)]]);
    }

    // --- What the system does not take ---

    #[test]
    fn a_refused_key_is_nobodys() {
        let desk = desk();
        desk.keyboard.refuse_next(0);
        assert_eq!(
            desk.a.emit(&[down(W)]),
            Err(InputError::Refused { sent: 0, total: 1 })
        );
        desk.b.emit(&tap(W)).unwrap();
        assert_eq!(desk.keyboard.take(), [tap(W)]);

        // Of a batch cut short, what went in is of the one that sent it.
        desk.keyboard.refuse_next(1);
        assert!(desk.a.emit(&[down(W), down(Q)]).is_err());
        assert_eq!(desk.keyboard.take(), [[down(W)]]);
        // It is to go up, so it keeps down nothing of another, which lifts it.
        let both = [down(W), up(W), down(Q), up(Q)];
        desk.b.emit(&both).unwrap();
        assert_eq!(desk.keyboard.take(), [both]);
        desk.hub.gone(&desk.ids[0]).unwrap();
        assert!(desk.keyboard.take().is_empty());
        assert!(desk.keyboard.down().is_empty());
    }

    /// The one that could not let it go does not want it: the up of another goes
    /// out, and it is what the first one owed.
    #[test]
    fn a_key_one_could_not_let_go_does_not_keep_that_of_another_down() {
        for key in [W, CTRL] {
            let desk = desk();
            desk.a.emit(&[down(key)]).unwrap();
            desk.keyboard.refuse_next(0);
            desk.a.emit(&[up(key)]).unwrap_err();
            desk.keyboard.take();

            // As it holds it and lets it go, and as a round of a loop taps it.
            desk.b.emit(&[down(key)]).unwrap();
            desk.b.emit(&[up(key)]).unwrap();
            assert_eq!(desk.keyboard.take(), [[down(key)], [up(key)]], "{key}");
            assert!(desk.keyboard.down().is_empty(), "{key}");
            desk.b.emit(&tap(key)).unwrap();
            assert_eq!(desk.keyboard.take(), [tap(key)], "{key}");

            // Nobody owes anything: a later try would lift what the user has down.
            desk.a.retry().unwrap();
            desk.hub.gone(&desk.ids[0]).unwrap();
            assert!(desk.keyboard.take().is_empty(), "{key}");
        }
    }

    #[test]
    fn a_key_owed_goes_up_as_another_goes_and_stays_for_who_wants_it() {
        let owed = || {
            let desk = desk();
            desk.a.emit(&[down(W)]).unwrap();
            desk.keyboard.refuse_next(0);
            desk.a.emit(&[up(W)]).unwrap_err();
            desk.b.emit(&[down(W)]).unwrap();
            desk.keyboard.take();
            desk
        };
        let desk = owed();
        desk.hub.gone(&desk.ids[1]).unwrap();
        assert_eq!(desk.keyboard.take(), [[up(W)]]);
        desk.a.retry().unwrap();
        assert!(desk.keyboard.take().is_empty());

        // The third one still wants it: neither of the others lifts it.
        let desk = owed();
        desk.c.emit(&[down(W)]).unwrap();
        desk.keyboard.take();
        desk.b.emit(&[up(W)]).unwrap();
        desk.a.retry().unwrap();
        assert!(desk.keyboard.take().is_empty());
        desk.c.emit(&[up(W)]).unwrap();
        assert_eq!(desk.keyboard.take(), [[up(W)]]);

        // Refused for both, it is still somebody's.
        let desk = owed();
        desk.keyboard.refuse_next(0);
        desk.b.emit(&[up(W)]).unwrap_err();
        assert_eq!(desk.keyboard.down(), [W]);
        desk.a.retry().unwrap();
        desk.b.retry().unwrap();
        assert!(desk.keyboard.down().is_empty());
    }

    // --- Let go by hand while another uses it ---

    /// The user lets W go, another panel taps it, and only then is the first one
    /// told: what was kept back of that tap goes out, or W is down for nobody.
    #[test]
    fn an_up_that_was_kept_back_goes_out_once_nobody_has_the_key() {
        let desk = desk();
        let tapped = || {
            desk.a.emit(&[down(W)]).unwrap();
            desk.keyboard.lift(ScanCode(W));
            desk.b.emit(&tap(W)).unwrap();
            assert_eq!(desk.keyboard.down(), [W]);
            desk.keyboard.take();
        };
        tapped();
        desk.a.forget(&[ScanCode(W)]);
        assert_eq!(desk.keyboard.take(), [[up(W)]]);
        assert!(desk.keyboard.down().is_empty());

        // Once: the next time there is nothing kept back.
        desk.a.emit(&[down(W)]).unwrap();
        desk.keyboard.lift(ScanCode(W));
        desk.keyboard.take();
        desk.a.forget(&[ScanCode(W)]);
        assert!(desk.keyboard.take().is_empty());

        // Another one holds it: it is the last one that lets it go.
        desk.c.emit(&[down(W)]).unwrap();
        tapped();
        desk.a.forget(&[ScanCode(W)]);
        assert!(desk.keyboard.take().is_empty());
        assert_eq!(desk.keyboard.down(), [W]);
        desk.c.emit(&[up(W)]).unwrap();
        assert_eq!(desk.keyboard.take(), [[up(W)]]);

        // One the system does not take is somebody's, to be tried again.
        tapped();
        desk.keyboard.refuse_next(0);
        desk.a.forget(&[ScanCode(W)]);
        assert_eq!(desk.keyboard.down(), [W]);
        for sender in [&desk.a, &desk.b, &desk.c] {
            sender.retry().unwrap();
        }
        assert!(desk.keyboard.down().is_empty());
    }

    // --- The session unlocked ---

    #[test]
    fn once_the_session_is_unlocked_every_panel_tries_again() {
        let desk = desk();
        let senders = [&desk.a, &desk.b, &desk.c];
        for (sender, key) in senders.into_iter().zip([W, Q, E]) {
            sender.emit(&[down(key)]).unwrap();
        }
        desk.b.emit(&[down(ONE)]).unwrap();
        // Locked, nothing that is sent goes in.
        desk.keyboard.refuse_all(3);
        for (sender, key) in senders.into_iter().zip([W, Q, E]) {
            sender.emit(&[up(key)]).unwrap_err();
        }
        desk.keyboard.take();
        assert_eq!(desk.keyboard.down(), [ONE, Q, W, E]);

        // One that still does not go up leaves the others theirs.
        desk.keyboard.refuse_next(0);
        assert!(desk.hub.retry_all().is_err());
        assert_eq!(desk.keyboard.down().len(), 2, "1 is held, and one is left");
        desk.hub.retry_all().unwrap();
        // What is held stays.
        assert_eq!(desk.keyboard.down(), [ONE]);
        desk.keyboard.take();
        desk.hub.retry_all().unwrap();
        assert!(desk.keyboard.take().is_empty());
        desk.b.emit(&[up(ONE)]).unwrap();
        assert!(desk.keyboard.down().is_empty());
    }

    /// The system counts what it was sent, which is not all the panel asked for.
    #[test]
    fn a_batch_cut_short_counts_without_what_was_kept_out() {
        let desk = desk();
        desk.a.emit(&[down(W)]).unwrap();
        desk.b.emit(&[down(W), down(Q), down(E)]).unwrap();
        desk.keyboard.take();

        // W is of the other: Q goes up, and E does not.
        desk.keyboard.refuse_next(1);
        assert!(desk.b.emit(&[up(W), up(Q), up(E)]).is_err());
        assert_eq!(desk.keyboard.take(), [[up(Q)]]);
        assert_eq!(desk.keyboard.down(), [W, E]);
        // So E is still of `b`, and only E.
        desk.hub.gone(&desk.ids[1]).unwrap();
        assert_eq!(desk.keyboard.take(), [[up(E)]]);
        desk.hub.gone(&desk.ids[0]).unwrap();
        assert!(desk.keyboard.down().is_empty());
    }

    #[test]
    fn a_key_that_did_not_go_up_is_still_its_own() {
        let desk = desk();
        desk.a.emit(&[down(W)]).unwrap();
        desk.keyboard.refuse_next(0);
        assert!(desk.a.emit(&[up(W)]).is_err());
        assert_eq!(desk.keyboard.down(), [W]);
        desk.keyboard.take();

        // Nor when it goes: it can be tried again.
        desk.keyboard.refuse_next(0);
        assert!(desk.hub.gone(&desk.ids[0]).is_err());
        desk.hub.gone(&desk.ids[0]).unwrap();
        assert_eq!(desk.keyboard.take(), [[up(W)]]);
        assert!(desk.keyboard.down().is_empty());
    }

    // --- A chord is not mixed ---

    #[test]
    fn the_modifiers_are_control_shift_alt_and_windows() {
        assert_eq!(
            MODIFIERS.map(ScanCode::get),
            [29, 42, 54, 56, 97, 100, 125, 126]
        );
        assert_eq!(CHORD_WAIT, Duration::from_millis(200));
    }

    /// Every modifier opens one: 5 comes in the middle and goes out after it.
    #[test]
    fn a_chord_is_not_split() {
        for modifier in [29, 42, 54, 56, 97, 100, 125, 126] {
            let whole = (0..TRIES).any(|_| {
                let desk = desk();
                let opened = Instant::now();
                desk.a.emit(&[down(modifier)]).unwrap();
                let five = desk.b_taps_five();
                let early = desk
                    .keyboard
                    .within(Duration::from_millis(20), |sent| sent.len() > 1);
                desk.a.emit(&[down(ONE)]).unwrap();
                desk.a.emit(&[up(ONE)]).unwrap();
                desk.a.emit(&[up(modifier)]).unwrap();
                let in_time = opened.elapsed() < CHORD_WAIT;
                wait_for(&five, "5 goes out");
                if !in_time {
                    return false;
                }
                assert!(!early, "5 went out with {modifier} down");
                assert_eq!(
                    desk.keyboard.batches(),
                    [
                        vec![down(modifier)],
                        vec![down(ONE)],
                        vec![up(ONE)],
                        vec![up(modifier)],
                        tap(FIVE),
                    ]
                );
                true
            });
            assert!(whole, "never quick enough to tell, with {modifier}");
        }
    }

    /// The others go on when the chord ends, and not when its time is up.
    #[test]
    fn the_end_of_a_chord_wakes_the_others() {
        type Act = fn(&Desk);
        let nothing: Act = |_| {};
        let ends: [(&str, Act, Act); 5] = [
            ("its modifier goes up", nothing, |desk| {
                desk.a.emit(&[up(CTRL)]).unwrap()
            }),
            ("it goes up with its key", nothing, |desk| {
                desk.a.emit(&[down(ONE), up(ONE), up(CTRL)]).unwrap()
            }),
            ("its panel goes", nothing, |desk| {
                desk.hub.gone(&desk.ids[0]).unwrap()
            }),
            (
                "its modifier stays down for another",
                |desk| {
                    desk.c.emit(&[down(CTRL)]).unwrap();
                    desk.b.emit(&tap(E)).unwrap();
                },
                |desk| desk.a.emit(&[up(CTRL)]).unwrap(),
            ),
            (
                "it holds another modifier from before",
                |desk| desk.a_holds(SHIFT),
                |desk| desk.a.emit(&[up(CTRL)]).unwrap(),
            ),
        ];
        for (name, before, end) in ends {
            let mut best = Duration::MAX;
            for _ in 0..TRIES {
                let desk = desk();
                before(&desk);
                let opened = Instant::now();
                desk.a.emit(&[down(CTRL)]).unwrap();
                desk.keyboard.take();
                let five = desk.b_taps_five();
                let early = desk
                    .keyboard
                    .within(Duration::from_millis(20), |sent| !sent.is_empty());
                assert!(
                    !early || opened.elapsed() >= CHORD_WAIT,
                    "{name}: 5 did not wait"
                );
                end(&desk);
                wait_for(&five, name);
                assert_eq!(desk.keyboard.batches().last(), Some(&tap(FIVE)), "{name}");
                best = best.min(opened.elapsed());
                if best < CHORD_WAIT {
                    break;
                }
            }
            assert!(best < CHORD_WAIT, "{name}: 5 waited {best:?}");
        }
    }

    #[test]
    fn nobody_waits_without_a_chord() {
        type Act = fn(&Desk);
        let befores: [(&str, Act); 4] = [
            ("a key that is no modifier is held", |desk| {
                desk.a.emit(&[down(W)]).unwrap()
            }),
            ("the modifier was refused", |desk| {
                desk.keyboard.refuse_next(0);
                desk.a.emit(&[down(CTRL)]).unwrap_err();
            }),
            ("the chord went whole in one batch", |desk| {
                let whole = [down(CTRL), down(ONE), up(ONE), up(CTRL)];
                desk.a.emit(&whole).unwrap()
            }),
            ("the modifier is held since long ago", |desk| {
                desk.a_holds(SHIFT)
            }),
        ];
        for (name, before) in befores {
            let best = at_best(|| {
                let desk = desk();
                before(&desk);
                time_of(|| desk.c.emit(&tap(FIVE)).unwrap())
            });
            assert!(best < CHORD_WAIT / 2, "{name}: it waited {best:?}");
        }
    }

    /// Both sides of the limit: not before it, and not much after. It counts
    /// from when the modifier went down, not from when the other one came.
    #[test]
    fn a_long_hold_does_not_make_the_other_wait() {
        let comes_late = Duration::from_millis(120);
        for comes in [Duration::ZERO, comes_late] {
            let mut best = Duration::MAX;
            for _ in 0..TRIES {
                let desk = desk();
                let opened = Instant::now();
                desk.a.emit(&[down(SHIFT)]).unwrap();
                // This is what is measured, not a way to be in order.
                thread::sleep(comes);
                desk.b.emit(&tap(FIVE)).unwrap();
                let went = opened.elapsed();
                assert!(went >= CHORD_WAIT, "it cut in after {went:?}");
                assert_eq!(desk.keyboard.batches(), [vec![down(SHIFT)], tap(FIVE)]);
                best = best.min(went);
                if best < CHORD_WAIT + comes_late / 2 {
                    break;
                }
            }
            assert!(
                best < CHORD_WAIT + comes_late / 2,
                "come after {comes:?}, it went out after {best:?}"
            );
        }
    }

    #[test]
    fn a_modifier_that_does_not_go_up_holds_nobody_for_ever() {
        let desk = desk();
        let opened = Instant::now();
        desk.a.emit(&[down(CTRL)]).unwrap();
        desk.keyboard.refuse_next(0);
        assert!(desk.a.emit(&[up(CTRL)]).is_err());
        let five = desk.b_taps_five();
        wait_for(&five, "5 goes out");
        // It is down: it is waited for as any other.
        assert!(opened.elapsed() >= CHORD_WAIT);
        assert_eq!(desk.keyboard.batches(), [vec![down(CTRL)], tap(FIVE)]);
        desk.hub.gone(&desk.ids[0]).unwrap();
        assert!(desk.keyboard.down().is_empty());
    }

    // --- A key held in one counts for the other ---

    #[test]
    fn a_held_shift_counts_for_the_other() {
        let desk = desk();
        desk.a_holds(SHIFT);
        desk.b.emit(&tap(ONE)).unwrap();
        assert_eq!(desk.keyboard.take(), [tap(ONE)]);
        assert_eq!(desk.keyboard.down(), [SHIFT]);

        // Its own shift+5 does not take it away.
        desk.b.emit(&[down(SHIFT)]).unwrap();
        desk.b.emit(&tap(FIVE)).unwrap();
        desk.b.emit(&[up(SHIFT)]).unwrap();
        assert_eq!(desk.keyboard.take(), [vec![down(SHIFT)], tap(FIVE)]);
        assert_eq!(desk.keyboard.down(), [SHIFT]);
        desk.a.emit(&[up(SHIFT)]).unwrap();
        assert_eq!(desk.keyboard.take(), [[up(SHIFT)]]);
    }

    // --- One that goes ---

    #[test]
    fn one_that_goes_leaves_nothing_down() {
        let desk = desk();
        desk.a.emit(&[down(W), down(Q), down(E)]).unwrap();
        desk.b.emit(&[down(Q), down(ONE)]).unwrap();
        desk.keyboard.take();

        // Not what another has, nor what another has alone.
        desk.hub.gone(&desk.ids[0]).unwrap();
        let mut sent = desk.keyboard.take().concat();
        sent.sort_by_key(|event| event.code.0);
        assert_eq!(sent, [up(W), up(E)]);
        assert_eq!(desk.keyboard.down(), [ONE, Q]);

        // Gone already, and one that never had anything: nothing is sent.
        desk.hub.gone(&desk.ids[0]).unwrap();
        desk.hub.gone(&desk.ids[2]).unwrap();
        assert!(desk.keyboard.take().is_empty());

        // The other is the last one now.
        desk.b.emit(&[up(Q), up(ONE)]).unwrap();
        assert_eq!(desk.keyboard.take(), [[up(Q), up(ONE)]]);

        // Come back, it starts over.
        desk.a.emit(&tap(W)).unwrap();
        assert_eq!(desk.keyboard.take(), [tap(W)]);
        assert!(desk.keyboard.down().is_empty());
    }

    // --- What did not go up ---

    #[test]
    fn a_key_that_did_not_go_up_is_tried_again() {
        let desk = desk();
        desk.a.emit(&[down(W), down(Q)]).unwrap();
        desk.a.retry().unwrap();
        desk.keyboard.refuse_next(0);
        desk.a.emit(&[up(W)]).unwrap_err();
        desk.keyboard.take();

        // Of its panel, and not of another. Until the system takes it.
        desk.b.retry().unwrap();
        desk.keyboard.refuse_next(0);
        desk.a.retry().unwrap_err();
        assert!(desk.keyboard.take().is_empty());
        desk.a.retry().unwrap();
        desk.a.retry().unwrap();
        // Q is held, and stays.
        assert_eq!(desk.keyboard.take(), [[up(W)]]);

        // Down again, it is wanted.
        desk.keyboard.refuse_next(0);
        desk.a.emit(&[up(Q)]).unwrap_err();
        desk.a.emit(&[down(Q)]).unwrap();
        desk.a.retry().unwrap();
        assert_eq!(desk.keyboard.take(), [[down(Q)]]);

        // Another has it by now: it is let go without being sent.
        desk.keyboard.refuse_next(0);
        desk.a.emit(&[up(Q)]).unwrap_err();
        desk.b.emit(&[down(Q)]).unwrap();
        desk.keyboard.take();
        desk.a.retry().unwrap();
        assert!(desk.keyboard.take().is_empty());
        desk.b.emit(&[up(Q)]).unwrap();
        assert!(desk.keyboard.down().is_empty());
    }

    /// Who sent it is told it failed, so nobody would let go of what went in.
    #[test]
    fn what_went_in_of_a_batch_cut_short_goes_up() {
        let desk = desk();
        desk.a.emit(&[down(W)]).unwrap();
        desk.keyboard.refuse_next(2);
        desk.a.emit(&[down(CTRL), down(W), down(Q)]).unwrap_err();
        desk.keyboard.take();
        desk.a.retry().unwrap();
        // W was down from before.
        assert_eq!(desk.keyboard.take(), [[up(CTRL)]]);
        assert_eq!(desk.keyboard.down(), [W]);
    }

    /// A chord is let go as it is by hand.
    #[test]
    fn the_modifiers_go_up_last() {
        let desk = desk();
        desk.a.emit(&[down(CTRL), down(SHIFT)]).unwrap();
        desk.a.emit(&[down(W)]).unwrap();
        desk.keyboard.take();
        desk.hub.gone(&desk.ids[0]).unwrap();
        assert_eq!(desk.keyboard.take(), [[up(W), up(CTRL), up(SHIFT)]]);
    }

    // --- Those that wait ---

    impl Desk {
        /// Panel `a` opens a chord with control that does not end by itself, for
        /// what does not measure a time.
        fn a_opens_a_chord(&self) {
            self.a.emit(&[down(CTRL)]).unwrap();
            let far = Instant::now() + Duration::from_secs(3600);
            self.hub.state().chord.as_mut().unwrap().opened = far;
        }

        /// `sender` sends `events` on a thread of its own, and is waiting as the
        /// `place`th once this returns. What comes back is how it went.
        fn waits(
            &self,
            place: usize,
            sender: &HubSender<FakeKeyboard>,
            events: Vec<KeyEvent>,
        ) -> Receiver<Result<(), InputError>> {
            let (say, sent) = mpsc::channel();
            let sender = sender.clone();
            thread::spawn(move || say.send(sender.emit(&events)));
            let limit = Instant::now() + FakeKeyboard::PATIENCE;
            while self.hub.state().waiting.len() != place {
                assert!(Instant::now() < limit, "it does not wait");
                thread::yield_now();
            }
            sent
        }
    }

    #[test]
    fn what_a_panel_had_waiting_is_not_sent_once_it_goes() {
        let desk = desk();
        desk.a_opens_a_chord();
        let of_b = desk.waits(1, &desk.b, vec![down(W)]);
        let of_c = desk.waits(2, &desk.c, tap(E));
        let of_b_too = desk.waits(3, &desk.b, tap(Q));

        desk.hub.gone(&desk.ids[1]).unwrap();
        // They end at once, with the chord still open, and say it went wrong.
        assert!(wait_for(&of_b, "the first of `b` ends").is_err());
        assert!(wait_for(&of_b_too, "the other of `b` ends").is_err());
        assert_eq!(desk.keyboard.batches(), [[down(CTRL)]]);

        // The other goes on waiting, and out.
        desk.a.emit(&[up(CTRL)]).unwrap();
        wait_for(&of_c, "that of `c` goes out").unwrap();
        // Come back, it sends as ever.
        desk.b.emit(&tap(W)).unwrap();
        let sent = [vec![down(CTRL)], vec![up(CTRL)], tap(E), tap(W)];
        assert_eq!(desk.keyboard.batches(), sent);
        assert!(desk.keyboard.down().is_empty());
        assert!(desk.hub.state().panels.is_empty());
        assert!(desk.hub.state().waiting.is_empty());
    }

    /// Nor does a panel that sends one chord after another keep the others out.
    #[test]
    fn those_that_wait_go_in_the_order_they_came() {
        let desk = desk();
        desk.a_opens_a_chord();
        let of_b = desk.waits(1, &desk.b, tap(W));
        let of_c = desk.waits(2, &desk.c, tap(E));
        desk.a.emit(&[up(CTRL)]).unwrap();
        desk.a.emit(&[down(SHIFT), down(ONE)]).unwrap();
        desk.a.emit(&[up(ONE), up(SHIFT)]).unwrap();
        wait_for(&of_b, "that of `b` goes out").unwrap();
        wait_for(&of_c, "that of `c` goes out").unwrap();
        let sent = [
            vec![down(CTRL)],
            vec![up(CTRL)],
            tap(W),
            tap(E),
            vec![down(SHIFT), down(ONE)],
            vec![up(ONE), up(SHIFT)],
        ];
        assert_eq!(desk.keyboard.batches(), sent);
    }

    #[test]
    fn a_modifier_let_go_by_hand_ends_its_chord() {
        let desk = desk();
        desk.a_opens_a_chord();
        let of_b = desk.waits(1, &desk.b, tap(W));
        desk.a.forget(&[ScanCode(CTRL)]);
        wait_for(&of_b, "that of `b` goes out").unwrap();
        assert_eq!(desk.keyboard.batches(), [vec![down(CTRL)], tap(W)]);
    }

    /// A keyboard that takes what it is sent and then panics, when it is told.
    #[derive(Clone, Default)]
    struct Panics {
        keyboard: FakeKeyboard,
        next: Arc<AtomicBool>,
    }

    impl InputSender for Panics {
        fn emit(&self, events: &[KeyEvent]) -> Result<(), InputError> {
            self.keyboard.emit(events)?;
            assert!(!self.next.swap(false, Ordering::SeqCst), "on purpose");
            Ok(())
        }
    }

    #[test]
    fn a_panic_while_it_sends_leaves_somebody_to_let_go() {
        for goes in [true, false] {
            let input = Panics::default();
            let hub = KeyHub::new(input.clone());
            let [a, b, _] = three().map(|id| hub.sender(id));
            input.next.store(true, Ordering::SeqCst);
            let of_a = a.clone();
            let sends = thread::spawn(move || of_a.emit(&[down(SHIFT), down(W)]));
            assert!(sends.join().is_err());
            assert_eq!(input.keyboard.down(), [W, SHIFT]);

            // The others still send. Nobody wants what may be down: it is to go
            // up, and W does with the tap of another.
            b.emit(&tap(W)).unwrap();
            assert_eq!(input.keyboard.down(), [SHIFT]);
            if goes {
                hub.gone(&PanelId::Screen).unwrap();
            } else {
                a.retry().unwrap();
            }
            assert!(input.keyboard.down().is_empty(), "{goes}");
        }
    }

    // --- Any order ---

    /// Numbers that look random, always the same for a seed (splitmix64).
    struct Dice(u64);

    impl Dice {
        fn below(&mut self, n: usize) -> usize {
            self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
            let mut z = self.0;
            z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
            z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
            ((z ^ (z >> 31)) % n as u64) as usize
        }

        fn one_in(&mut self, n: usize) -> bool {
            self.below(n) == 0
        }

        fn of<T: Copy>(&mut self, all: &[T]) -> T {
            all[self.below(all.len())]
        }
    }

    const ANY_KEY: [u16; 6] = [W, Q, ONE, CTRL, SHIFT, ALT];

    /// The first seed of each test of any order: the others follow it.
    const SEED: u64 = 20_261_230;

    /// What the orders came to, so that they do not all turn out to be easy.
    #[derive(Debug, Default)]
    struct Tally {
        orders: usize,
        kept_out: usize,
        refused: usize,
        by_hand: usize,
        by_hand_and_tapped: usize,
        retried: usize,
        gone: usize,
        others_with_a_modifier_down: usize,
    }

    /// Who has each key, as it should be: the panels, by their number, and
    /// whether each wants it down or only could not let it go.
    #[derive(Debug, Default)]
    struct Owners(BTreeMap<u16, BTreeMap<usize, bool>>);

    impl Owners {
        fn of(&self, key: u16) -> Vec<usize> {
            let owners = self.0.get(&key).into_iter().flatten();
            owners.map(|(who, _)| *who).collect()
        }

        fn another_wants(&self, key: u16, who: usize) -> bool {
            let mut owners = self.0.get(&key).into_iter().flatten();
            owners.any(|(owner, wants)| *owner != who && *wants)
        }

        fn is_wanted(&self, key: u16) -> bool {
            self.another_wants(key, usize::MAX)
        }

        fn keys_of(&self, who: usize) -> Vec<u16> {
            let has = |(key, owners): (&u16, &BTreeMap<usize, bool>)| {
                owners.contains_key(&who).then_some(*key)
            };
            self.0.iter().filter_map(has).collect()
        }

        fn owed_by(&self, who: usize) -> Vec<u16> {
            let mut keys = self.keys_of(who);
            keys.retain(|key| !self.0[key][&who]);
            keys
        }

        fn drop_key(&mut self, key: u16, who: usize) {
            if let Some(owners) = self.0.get_mut(&key) {
                owners.remove(&who);
            }
        }

        /// The system let `key` go: nobody owes it.
        fn went_up(&mut self, key: u16) {
            if let Some(owners) = self.0.get_mut(&key) {
                owners.retain(|_, wants| *wants);
            }
        }

        /// `who` lets `key` go: it goes up, unless another wants it.
        fn let_go(&mut self, key: u16, who: usize) {
            self.drop_key(key, who);
            if !self.is_wanted(key) {
                self.went_up(key);
            }
        }

        /// The system took `event`, of a batch that went `whole` or was cut short.
        fn note(&mut self, event: &KeyEvent, who: usize, whole: bool) {
            match event.value {
                KeyValue::Down => {
                    let owners = self.0.entry(event.code.0).or_default();
                    let wants = owners.entry(who).or_insert(whole);
                    *wants |= whole;
                }
                KeyValue::Up => self.let_go(event.code.0, who),
            }
        }

        /// The system did not take `event`.
        fn note_refused(&mut self, event: &KeyEvent, who: usize) {
            let owners = self.0.entry(event.code.0).or_default();
            if let Some(wants) = owners.get_mut(&who).filter(|_| event.value == KeyValue::Up) {
                *wants = false;
            }
        }
    }

    /// `orders` of three panels, one after the other, and what is wrong with
    /// the first that is. While a chord is open the others wait for it, so its
    /// panel nearly always goes on; a few times another one comes, waits, and
    /// from then on the modifier is held.
    fn any_order(seed: u64, orders: usize) -> Result<Tally, String> {
        let Desk {
            keyboard,
            hub,
            ids,
            a,
            b,
            c,
        } = desk();
        let senders = [a, b, c];
        let mut dice = Dice(seed);
        let mut owners = Owners::default();
        let mut tally = Tally::default();
        // The panel with a chord open, and with which modifiers.
        let mut chord: Option<(usize, BTreeSet<u16>)> = None;
        let mut waits_left = 4;
        // The keys with an up kept back since they last went up.
        let mut kept_back = BTreeSet::new();

        for step in 0..orders {
            let mut who = dice.below(3);
            if let Some((opener, _)) = &chord {
                if who != *opener {
                    if waits_left > 0 && dice.one_in(25) {
                        waits_left -= 1;
                        chord = None;
                    } else {
                        who = *opener;
                    }
                }
            }
            let mine = owners.keys_of(who);
            let what;
            let wrong = |what: &str, why: String| {
                Err(format!(
                    "seed {seed}, order {step}, panel {who}: {what}: {why}"
                ))
            };
            match dice.below(20) {
                // Its panel goes.
                0 => {
                    what = "gone".to_string();
                    tally.gone += 1;
                    let mut lifts: Vec<u16> = mine.clone();
                    lifts.retain(|key| !owners.another_wants(*key, who));
                    kept_back.extend(mine.iter().filter(|key| !lifts.contains(key)));
                    if let Err(e) = hub.gone(&ids[who]) {
                        return wrong(&what, e.to_string());
                    }
                    let mut sent = keyboard.take().concat();
                    sent.sort_by_key(|event| event.code.0);
                    let expected: Vec<KeyEvent> = lifts.into_iter().map(up).collect();
                    if sent != expected {
                        return wrong(&what, format!("sent {sent:?} and not {expected:?}"));
                    }
                    for key in mine {
                        owners.let_go(key, who);
                    }
                    chord = chord.filter(|(opener, _)| *opener != who);
                }
                // The user lets a key go: some of those that have it see it, and
                // the others stay on.
                1 if !mine.is_empty() => {
                    let key = dice.of(&mine);
                    what = format!("{key} let go by hand");
                    tally.by_hand += 1;
                    keyboard.lift(ScanCode(key));
                    // Another may tap it before they see it.
                    let other = (who + 1 + dice.below(2)) % 3;
                    if chord.is_none() && !owners.of(key).contains(&other) && dice.one_in(2) {
                        tally.by_hand_and_tapped += 1;
                        if let Err(e) = senders[other].emit(&tap(key)) {
                            return wrong(&what, e.to_string());
                        }
                        if owners.is_wanted(key) {
                            kept_back.insert(key);
                        } else {
                            owners.went_up(key);
                        }
                        keyboard.take();
                    }
                    for owner in owners.of(key) {
                        if dice.one_in(3) {
                            continue;
                        }
                        senders[owner].forget(&[ScanCode(key)]);
                        owners.drop_key(key, owner);
                        // Only what was kept back, once nobody wants it.
                        let sent = keyboard.take();
                        if sent.is_empty() {
                            continue;
                        }
                        let may = kept_back.remove(&key) && !owners.is_wanted(key);
                        if !may || sent != [[up(key)]] {
                            return wrong(&what, format!("sent {sent:?}"));
                        }
                        owners.went_up(key);
                    }
                }
                // What it could not let go.
                2 if !owners.owed_by(who).is_empty() => {
                    what = "retry".to_string();
                    tally.retried += 1;
                    let owed = owners.owed_by(who);
                    let mut expected = owed.clone();
                    expected.retain(|key| !owners.another_wants(*key, who));
                    if let Err(e) = senders[who].retry() {
                        return wrong(&what, e.to_string());
                    }
                    let mut sent = keyboard.take().concat();
                    sent.sort_by_key(|event| event.code.0);
                    let expected: Vec<KeyEvent> = expected.into_iter().map(up).collect();
                    if sent != expected {
                        return wrong(&what, format!("sent {sent:?} and not {expected:?}"));
                    }
                    for key in owed {
                        owners.let_go(key, who);
                        if let Some((_, open)) = chord.as_mut().filter(|(by, _)| *by == who) {
                            open.remove(&key);
                        }
                    }
                    chord = chord.filter(|(_, open)| !open.is_empty());
                }
                roll => {
                    let events: Vec<KeyEvent> = match roll {
                        2..=6 => vec![down(dice.of(&ANY_KEY))],
                        7..=9 => tap(dice.of(&ANY_KEY)),
                        10..=15 if !mine.is_empty() => vec![up(dice.of(&mine))],
                        16..=17 => mine.iter().rev().copied().map(up).collect(),
                        _ => (0..=dice.below(4))
                            .map(|_| {
                                let key = dice.of(&ANY_KEY);
                                if dice.one_in(2) {
                                    down(key)
                                } else {
                                    up(key)
                                }
                            })
                            .collect(),
                    };
                    what = format!("{events:?}");
                    let expected: Vec<KeyEvent> = events
                        .iter()
                        .filter(|e| {
                            e.value == KeyValue::Down || !owners.another_wants(e.code.0, who)
                        })
                        .copied()
                        .collect();
                    tally.kept_out += events.len() - expected.len();
                    for event in events.iter().filter(|event| !expected.contains(event)) {
                        kept_back.insert(event.code.0);
                    }
                    let held: Vec<u16> = keyboard.down();
                    if held.iter().any(|key| {
                        MODIFIERS.contains(&ScanCode(*key)) && !owners.of(*key).contains(&who)
                    }) {
                        tally.others_with_a_modifier_down += 1;
                    }
                    // Only of a batch that goes whole: whether a key kept out of
                    // one cut short was let go is not something to rely on.
                    let whole = !events.is_empty() && expected.len() == events.len();
                    let refused = (whole && dice.one_in(12)).then(|| dice.below(expected.len()));
                    if let Some(sent) = refused {
                        tally.refused += 1;
                        keyboard.refuse_next(sent);
                    }
                    let answer = senders[who].emit(&events);
                    if answer.is_err() != refused.is_some() {
                        return wrong(&what, format!("answered {answer:?}"));
                    }
                    let taken = &expected[..refused.unwrap_or(expected.len())];
                    let batches: Vec<Vec<KeyEvent>> = (!taken.is_empty())
                        .then(|| taken.to_vec())
                        .into_iter()
                        .collect();
                    let sent = keyboard.take();
                    if sent != batches {
                        return wrong(&what, format!("sent {sent:?} and not {batches:?}"));
                    }
                    for event in &events[refused.unwrap_or(events.len())..] {
                        owners.note_refused(event, who);
                    }
                    // What was kept out is let go too.
                    for event in &events[..refused.unwrap_or(events.len())] {
                        owners.note(event, who, refused.is_none());
                        if !MODIFIERS.contains(&event.code) {
                            continue;
                        }
                        if event.value == KeyValue::Down {
                            let open = chord.get_or_insert_with(|| (who, BTreeSet::new()));
                            open.1.insert(event.code.0);
                        } else if let Some((opener, open)) = &mut chord {
                            if *opener == who {
                                open.remove(&event.code.0);
                            }
                        }
                    }
                    chord = chord.filter(|(_, open)| !open.is_empty());
                }
            }
            tally.orders += 1;
            // After each one, a key that is down is somebody's.
            for key in keyboard.down() {
                if owners.of(key).is_empty() {
                    return wrong(&what, format!("{key} is down and nobody has it"));
                }
            }
        }

        // All let go, half of the times as a panel does and half as it goes.
        for who in 0..3 {
            let keys = owners.keys_of(who);
            let ups: Vec<KeyEvent> = keys.iter().rev().copied().map(up).collect();
            let done = if seed.is_multiple_of(2) {
                hub.gone(&ids[who])
            } else {
                senders[who].emit(&ups)
            };
            done.map_err(|e| format!("seed {seed}, at the end: {e}"))?;
            for key in keys {
                owners.let_go(key, who);
            }
        }
        match keyboard.down() {
            stuck if stuck.is_empty() => Ok(tally),
            stuck => Err(format!("seed {seed}, at the end: stuck {stuck:?}")),
        }
    }

    /// 10,000 orders, in 20 runs at once: each only waits for a chord a few times.
    #[test]
    fn any_order_ends_with_every_key_up() {
        let runs: Vec<_> = (0..20)
            .map(|n| thread::spawn(move || any_order(SEED + n, 500)))
            .collect();
        let mut all = Tally::default();
        for (n, run) in runs.into_iter().enumerate() {
            let tally = run
                .join()
                .unwrap_or_else(|_| panic!("seed {} panicked", SEED + n as u64))
                .unwrap_or_else(|wrong| panic!("{wrong}"));
            all.orders += tally.orders;
            all.kept_out += tally.kept_out;
            all.refused += tally.refused;
            all.by_hand += tally.by_hand;
            all.by_hand_and_tapped += tally.by_hand_and_tapped;
            all.retried += tally.retried;
            all.gone += tally.gone;
            all.others_with_a_modifier_down += tally.others_with_a_modifier_down;
        }
        assert_eq!(all.orders, 10_000);
        for (what, times) in [
            ("kept out", all.kept_out),
            ("refused", all.refused),
            ("by hand", all.by_hand),
            ("gone", all.gone),
            (
                "with the modifier of another",
                all.others_with_a_modifier_down,
            ),
        ] {
            assert!(times >= 100, "{what}: only {times}, {all:?}");
        }
        for times in [all.by_hand_and_tapped, all.retried] {
            assert!(times >= 20, "it is rare, and only came to {all:?}");
        }
    }

    thread_local! {
        /// The number of the panel this thread is.
        static WHO: Cell<usize> = const { Cell::new(usize::MAX) };
        /// When what it is sending was asked for.
        static ASKED: Cell<Option<Instant>> = const { Cell::new(None) };
        /// Whether it sends a tap, which has its key only while it is sent.
        static TAPS: Cell<bool> = const { Cell::new(false) };
    }

    /// What a [`Witness`] knows.
    #[derive(Default)]
    struct Seen {
        down: BTreeSet<u16>,
        /// Who has each key for sure: from when it went down until its panel is
        /// about to let it go.
        has: BTreeMap<u16, BTreeSet<usize>>,
        /// The modifiers of the chords that are open, since when, and of whom.
        chords: BTreeMap<(usize, u16), Instant>,
        wrong: Option<String>,
    }

    /// A keyboard several threads send to at once. It looks at each send as it
    /// comes: whether it lands in the chord of another, lifts what another has
    /// or comes in while another is still coming in.
    #[derive(Clone, Default)]
    struct Witness {
        seen: Arc<Mutex<Seen>>,
        busy: Arc<AtomicBool>,
    }

    impl Witness {
        fn seen(&self) -> MutexGuard<'_, Seen> {
            self.seen.lock().unwrap()
        }

        /// Panel `who` is about to let `keys` go: from here on it may be so.
        fn letting_go(&self, who: usize, keys: &[u16]) {
            let mut seen = self.seen();
            for key in keys {
                seen.chords.remove(&(who, *key));
                if let Some(owners) = seen.has.get_mut(key) {
                    owners.remove(&who);
                }
            }
        }
    }

    impl InputSender for Witness {
        fn emit(&self, events: &[KeyEvent]) -> Result<(), InputError> {
            let who = WHO.get();
            let two_at_once = self.busy.swap(true, Ordering::SeqCst);
            // Room for another one to come in, if it can.
            thread::yield_now();
            let mut seen = self.seen();
            let mut wrong = two_at_once.then(|| "two sends at once".to_string());
            let split = seen
                .chords
                .iter()
                .find(|((owner, _), since)| *owner != who && since.elapsed() < CHORD_WAIT);
            if let Some(((owner, key), _)) = split {
                wrong = Some(format!(
                    "{events:?} came in the chord of {owner}, with {key}"
                ));
            }
            for event in events {
                let key = event.code.0;
                match event.value {
                    KeyValue::Down => {
                        seen.down.insert(key);
                        if !TAPS.get() {
                            seen.has.entry(key).or_default().insert(who);
                        }
                        if MODIFIERS.contains(&event.code) {
                            let asked = ASKED.get().expect("it says when");
                            seen.chords.insert((who, key), asked);
                        }
                    }
                    KeyValue::Up => {
                        seen.down.remove(&key);
                        let others = seen.has.get(&key).into_iter().flatten();
                        if let Some(other) = others.copied().find(|other| *other != who) {
                            wrong = Some(format!("it lifted {key}, which {other} has"));
                        }
                        seen.chords.remove(&(who, key));
                        if let Some(owners) = seen.has.get_mut(&key) {
                            owners.remove(&who);
                        }
                    }
                }
            }
            if let Some(wrong) = wrong {
                seen.wrong.get_or_insert(format!("panel {who}: {wrong}"));
            }
            drop(seen);
            self.busy.store(false, Ordering::SeqCst);
            Ok(())
        }
    }

    /// The three at once, each on its thread, as fast as they can: chords step
    /// by step, taps and keys held for a while.
    #[test]
    fn three_at_once_split_no_chord_and_leave_nothing_down() {
        for seed in SEED..SEED + 10 {
            let witness = Witness::default();
            let hub = KeyHub::new(witness.clone());
            let (say, done) = mpsc::channel();
            for (who, id) in three().into_iter().enumerate() {
                let (sender, witness, say) = (hub.sender(id), witness.clone(), say.clone());
                thread::spawn(move || {
                    WHO.set(who);
                    let mut dice = Dice(seed * 10 + who as u64);
                    let send = |events: &[KeyEvent]| {
                        ASKED.set(Some(Instant::now()));
                        sender.emit(events).unwrap();
                        thread::yield_now();
                    };
                    let let_go = |key: u16| {
                        witness.letting_go(who, &[key]);
                        send(&[up(key)]);
                    };
                    let mut held = None;
                    for _ in 0..300 {
                        let key = dice.of(&[W, Q, ONE]);
                        match dice.below(4) {
                            0 | 1 => {
                                let modifier = dice.of(&[CTRL, SHIFT]);
                                send(&[down(modifier)]);
                                if held != Some(key) {
                                    send(&[down(key)]);
                                    let_go(key);
                                }
                                let_go(modifier);
                            }
                            2 if held != Some(key) => {
                                TAPS.set(true);
                                send(&tap(key));
                                TAPS.set(false);
                            }
                            _ => match held.take() {
                                Some(key) => let_go(key),
                                None => {
                                    send(&[down(key)]);
                                    held = Some(key);
                                }
                            },
                        }
                    }
                    if let Some(key) = held {
                        let_go(key);
                    }
                    let _ = say.send(());
                });
            }
            for _ in 0..3 {
                wait_for(&done, &format!("seed {seed}: the three end"));
            }
            let seen = witness.seen();
            assert_eq!(seen.wrong, None, "seed {seed}");
            assert!(seen.down.is_empty(), "seed {seed}: stuck {:?}", seen.down);
        }
    }
}
