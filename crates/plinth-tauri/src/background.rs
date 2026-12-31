//! The `Background` of the app: each loop runs on a thread of its own, with
//! its own sender, away from the panel. Nothing here takes the panel: a
//! loop is told to stop through a channel, and a loop whose send fails says
//! so through another, which the thread that watches the held keys reads
//! (see `lib.rs`).

use std::collections::BTreeMap;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Condvar, Mutex, PoisonError};
use std::time::{Duration, Instant};

use plinth_application::plan::{send_plan_until, Sent};
use plinth_application::ports::{Background, InputSender, LoopJob};
use plinth_domain::ComponentId;

/// The longest [`ThreadBackground::stop_all`] waits for the loops to end.
pub const STOP_ALL_WAIT: Duration = Duration::from_secs(1);

/// Makes the sender of a new loop: one per thread, so no sender is shared.
type MakeSender = dyn Fn() -> Box<dyn InputSender + Send> + Send + Sync;

/// How many loop threads have not ended yet, and the signal that one did.
#[derive(Default)]
struct Running {
    count: Mutex<usize>,
    ended: Condvar,
}

/// Counts its thread out of [`Running`] when the thread ends, even if it
/// panics.
struct EndOfLoop(Arc<Running>);

impl Drop for EndOfLoop {
    fn drop(&mut self) {
        let mut count = self.0.count.lock().unwrap_or_else(PoisonError::into_inner);
        *count -= 1;
        self.0.ended.notify_all();
    }
}

/// A `Background` that runs each loop on a thread of its own:
///
/// - a round sends the job's plan with [`send_plan_until`], and the next
///   round starts `every` after the planned start of this one, so a late
///   wake-up does not add up round after round, or as soon as it ends if it
///   took longer ([`Schedule`]);
/// - every wait, inside a round and between rounds, is a `recv_timeout` on
///   the thread's stop channel, so a stop ends it at once: in the middle of
///   a round, the round lets go of what it holds (a held key, then its
///   modifiers) and sends nothing more, so no key stays down and a stop
///   takes no longer than one send;
/// - a send that fails ends the loop: [`send_plan_until`] lets go of what that
///   round put down, and the id goes to `failed` and `wake` is called, so
///   the panel forgets the loop. A loop already told to stop says nothing.
///
/// `stop` and `start` never wait for a thread; only `stop_all` does, at
/// most [`STOP_ALL_WAIT`].
pub struct ThreadBackground {
    make_sender: Box<MakeSender>,
    /// The stop channel of every loop started and not stopped, by its id.
    loops: Mutex<BTreeMap<ComponentId, Sender<()>>>,
    running: Arc<Running>,
    failed: Sender<ComponentId>,
    wake: Arc<dyn Fn() + Send + Sync>,
}

impl ThreadBackground {
    /// A background whose loops each send through a sender `make_sender`
    /// gives them, and report a failed send to `failed`, then call `wake`.
    pub fn new<S, F>(
        make_sender: F,
        failed: Sender<ComponentId>,
        wake: Arc<dyn Fn() + Send + Sync>,
    ) -> Self
    where
        S: InputSender + Send + 'static,
        F: Fn() -> S + Send + Sync + 'static,
    {
        Self {
            make_sender: Box::new(move || Box::new(make_sender())),
            loops: Mutex::new(BTreeMap::new()),
            running: Arc::new(Running::default()),
            failed,
            wake,
        }
    }

    fn loops(&self) -> std::sync::MutexGuard<'_, BTreeMap<ComponentId, Sender<()>>> {
        self.loops.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl Background for ThreadBackground {
    fn start(&self, id: ComponentId, job: LoopJob) {
        let (stop, stopped) = mpsc::channel();
        if let Some(before) = self.loops().insert(id.clone(), stop) {
            // In place of what ran for it: told to stop, not waited for.
            let _ = before.send(());
        }
        *self
            .running
            .count
            .lock()
            .unwrap_or_else(PoisonError::into_inner) += 1;
        let end = EndOfLoop(Arc::clone(&self.running));
        let sender = (self.make_sender)();
        let failed = self.failed.clone();
        let wake = Arc::clone(&self.wake);
        let spawned = std::thread::Builder::new()
            .name(format!("plinth-loop-{}", id.as_str()))
            .spawn(move || {
                // Declared first, dropped last: the loop counts as ended once
                // its sender is gone.
                let _end = end;
                let sender = sender;
                run_loop(&id, &job, sender.as_ref(), &stopped, &failed, wake.as_ref());
            });
        if let Err(e) = spawned {
            // The closure, and the count it carried, are dropped with the error.
            eprintln!("plinth: could not start a loop: {e}");
        }
    }

    fn stop(&self, id: &ComponentId) {
        if let Some(stop) = self.loops().remove(id) {
            let _ = stop.send(());
        }
    }

    fn stop_all(&self) {
        for (_, stop) in std::mem::take(&mut *self.loops()) {
            let _ = stop.send(());
        }
        let count = self
            .running
            .count
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        let _ = self
            .running
            .ended
            .wait_timeout_while(count, STOP_ALL_WAIT, |count| *count > 0);
    }
}

/// When each round of a loop starts.
struct Schedule {
    planned: Instant,
    every: Duration,
}

impl Schedule {
    fn new(start: Instant, every: Duration) -> Self {
        Schedule {
            planned: start,
            every,
        }
    }

    /// The start of the next round, given that the last one ended at `now`:
    /// one period after the planned start of the last, so a late wake-up
    /// does not push every round after it back, or `now` if that time has
    /// gone by, and the rounds after it count from there.
    fn after_round(&mut self, now: Instant) -> Instant {
        self.planned = (self.planned + self.every).max(now);
        self.planned
    }
}

/// The rounds of one loop, until `stopped` says so or is dropped, or a send
/// fails. A stop ends a wait inside a round too: the round lets go of what
/// it holds and sends nothing more ([`send_plan_until`]).
fn run_loop(
    id: &ComponentId,
    job: &LoopJob,
    sender: &(dyn InputSender + Send),
    stopped: &Receiver<()>,
    failed: &Sender<ComponentId>,
    wake: &(dyn Fn() + Send + Sync),
) {
    // Waits `time` unless a stop comes first: whether to go on.
    let wait =
        |time: Duration| matches!(stopped.recv_timeout(time), Err(RecvTimeoutError::Timeout));
    let mut schedule = Schedule::new(Instant::now(), job.every);
    loop {
        // A key an earlier send of its panel could not let go.
        let _ = sender.retry();
        let mut stop_seen = false;
        let sent = send_plan_until(&job.plan, sender, |time| {
            let go_on = wait(time);
            stop_seen |= !go_on;
            go_on
        });
        match sent {
            Ok(Sent::Done) => {}
            Ok(Sent::Stopped) => return,
            Err(e) => {
                // A loop already told to stop was forgotten by the panel then.
                if !stop_seen && matches!(stopped.try_recv(), Err(mpsc::TryRecvError::Empty)) {
                    eprintln!("plinth: the loop of `{}` stopped: {e}", id.as_str());
                    let _ = failed.send(id.clone());
                    wake();
                } else {
                    eprintln!(
                        "plinth: the loop of `{}` could not let go: {e}",
                        id.as_str()
                    );
                }
                return;
            }
        }
        let next = schedule.after_round(Instant::now());
        if !wait(next.saturating_duration_since(Instant::now())) {
            return;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use plinth_application::plan::{Op, Plan, TimedOp};
    use plinth_application::{InputError, KeyEvent};
    use plinth_domain::ScanCode;
    use std::sync::atomic::{AtomicUsize, Ordering};

    const SHIFT: ScanCode = ScanCode(42);
    const W: ScanCode = ScanCode(17);
    const Q: ScanCode = ScanCode(16);

    /// Long enough for anything a test waits for to have happened.
    const PATIENCE: Duration = Duration::from_secs(2);

    /// A sender a loop owns: it tells the test every batch through a
    /// channel, with when it was sent, and fails its `fail_at`th send.
    struct ChannelSender {
        sent: Sender<(Instant, Vec<KeyEvent>)>,
        fail_at: Option<usize>,
        calls: AtomicUsize,
    }

    impl InputSender for ChannelSender {
        fn emit(&self, events: &[KeyEvent]) -> Result<(), InputError> {
            let call = self.calls.fetch_add(1, Ordering::SeqCst) + 1;
            if Some(call) == self.fail_at {
                return Err(InputError::System(format!("emit {call} failed")));
            }
            let _ = self.sent.send((Instant::now(), events.to_vec()));
            Ok(())
        }
    }

    /// A background, what its loops send, the ids of the loops that failed
    /// and how many times it woke the watcher.
    type Harness = (
        ThreadBackground,
        Receiver<(Instant, Vec<KeyEvent>)>,
        Receiver<ComponentId>,
        Arc<AtomicUsize>,
    );

    /// A background whose loops send through [`ChannelSender`]s, each
    /// failing its `fail_at`th send: the background, what the loops send,
    /// the ids of the loops that failed and how many times it woke the
    /// panel's watcher.
    fn background(fail_at: Option<usize>) -> Harness {
        let (sent, batches) = mpsc::channel();
        let (failed, failures) = mpsc::channel();
        let woken = Arc::new(AtomicUsize::new(0));
        let wake = {
            let woken = Arc::clone(&woken);
            Arc::new(move || {
                woken.fetch_add(1, Ordering::SeqCst);
            })
        };
        let background = ThreadBackground::new(
            move || ChannelSender {
                sent: sent.clone(),
                fail_at,
                calls: AtomicUsize::new(0),
            },
            failed,
            wake,
        );
        (background, batches, failures, woken)
    }

    /// A job that taps `key` in one batch, every `every_ms`.
    fn tapping(key: ScanCode, every_ms: u64) -> LoopJob {
        LoopJob {
            plan: Plan {
                ops: vec![TimedOp {
                    at: Duration::ZERO,
                    op: Op::Emit(vec![KeyEvent::down(key), KeyEvent::up(key)]),
                }],
                on_success: vec![],
            },
            every: Duration::from_millis(every_ms),
        }
    }

    /// Every batch `batches` gives in `window`, never waiting longer.
    fn sent_within(batches: &Receiver<(Instant, Vec<KeyEvent>)>, window: Duration) -> usize {
        let end = Instant::now() + window;
        let mut count = 0;
        while let Some(left) = end.checked_duration_since(Instant::now()) {
            match batches.recv_timeout(left) {
                Ok(_) => count += 1,
                Err(_) => break,
            }
        }
        count
    }

    #[test]
    fn a_loop_sends_its_body_every_period() {
        let (background, batches, failures, _) = background(None);
        let farm = ComponentId::new("farm");
        background.start(farm.clone(), tapping(Q, 20));

        // Three rounds, the first at once, the k-th no sooner than k periods
        // after it: a round may follow a late one by less than a period.
        let rounds: Vec<(Instant, Vec<KeyEvent>)> = (0..3)
            .map(|_| batches.recv_timeout(PATIENCE).expect("a round in time"))
            .collect();
        for (_, events) in &rounds {
            assert_eq!(events, &vec![KeyEvent::down(Q), KeyEvent::up(Q)]);
        }
        for (k, (at, _)) in rounds.iter().enumerate().skip(1) {
            let since = *at - rounds[0].0;
            let periods = Duration::from_millis(20 * k as u64);
            assert!(since + Duration::from_millis(1) >= periods, "{since:?}");
            assert!(since < periods + Duration::from_millis(500), "{since:?}");
        }
        background.stop(&farm);
        assert!(failures.try_recv().is_err());
    }

    #[test]
    fn stopping_a_loop_sends_nothing_more() {
        let (background, batches, failures, woken) = background(None);
        let farm = ComponentId::new("farm");
        background.start(farm.clone(), tapping(Q, 20));
        batches.recv_timeout(PATIENCE).expect("the first round");

        background.stop(&farm);
        // A round already on its way may still go out, and nothing after it.
        assert!(sent_within(&batches, Duration::from_millis(300)) <= 1);
        assert_eq!(sent_within(&batches, Duration::from_millis(100)), 0);
        // A stop is no failure.
        assert!(failures.try_recv().is_err());
        assert_eq!(woken.load(Ordering::SeqCst), 0);

        // Another loop of the same button, started again, runs on its own.
        background.start(farm.clone(), tapping(W, 20));
        let (_, events) = batches
            .recv_timeout(PATIENCE)
            .expect("a round of the new loop");
        assert_eq!(events, vec![KeyEvent::down(W), KeyEvent::up(W)]);
        background.stop(&farm);
    }

    #[test]
    fn a_failed_send_stops_the_loop_and_releases() {
        // Shift down, W down, then W up fails.
        let (background, batches, failures, woken) = background(Some(3));
        let spin = ComponentId::new("spin");
        let job = LoopJob {
            plan: Plan {
                ops: [
                    (0, vec![KeyEvent::down(SHIFT)]),
                    (40, vec![KeyEvent::down(W)]),
                    (80, vec![KeyEvent::up(W)]),
                    (120, vec![KeyEvent::up(SHIFT)]),
                ]
                .into_iter()
                .map(|(ms, events)| TimedOp {
                    at: Duration::from_millis(ms),
                    op: Op::Emit(events),
                })
                .collect(),
                on_success: vec![],
            },
            every: Duration::from_millis(20),
        };
        background.start(spin.clone(), job);

        // The loop says it failed, once, and wakes the watcher: the wake comes
        // just after the report, so it is awaited, not read at once.
        assert_eq!(failures.recv_timeout(PATIENCE), Ok(spin));
        let deadline = Instant::now() + PATIENCE;
        while woken.load(Ordering::SeqCst) == 0 && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(1));
        }
        assert_eq!(woken.load(Ordering::SeqCst), 1);
        // What that round put down went up, the last one down first.
        let sent: Vec<Vec<KeyEvent>> = std::iter::from_fn(|| batches.try_recv().ok())
            .map(|(_, events)| events)
            .collect();
        assert_eq!(
            sent,
            vec![
                vec![KeyEvent::down(SHIFT)],
                vec![KeyEvent::down(W)],
                vec![KeyEvent::up(W), KeyEvent::up(SHIFT)],
            ]
        );
        // And nothing more goes out.
        assert_eq!(sent_within(&batches, Duration::from_millis(200)), 0);
        assert!(failures.try_recv().is_err());
    }

    /// A round of shift+W held 2500 ms, once every 3 s: shift down, W down
    /// 40 ms later, W up 2500 ms after that and shift up 40 ms later.
    fn long_round() -> LoopJob {
        LoopJob {
            plan: Plan {
                ops: [
                    (0, vec![KeyEvent::down(SHIFT)]),
                    (40, vec![KeyEvent::down(W)]),
                    (2540, vec![KeyEvent::up(W)]),
                    (2580, vec![KeyEvent::up(SHIFT)]),
                ]
                .into_iter()
                .map(|(ms, events)| TimedOp {
                    at: Duration::from_millis(ms),
                    op: Op::Emit(events),
                })
                .collect(),
                on_success: vec![],
            },
            every: Duration::from_millis(3000),
        }
    }

    /// Waits for the round of [`long_round`] to have put shift and W down.
    fn until_held(batches: &Receiver<(Instant, Vec<KeyEvent>)>) {
        for down in [SHIFT, W] {
            let (_, events) = batches.recv_timeout(PATIENCE).expect("a key down");
            assert_eq!(events, vec![KeyEvent::down(down)]);
        }
    }

    #[test]
    fn stopping_mid_round_lets_go_at_once() {
        let (background, batches, failures, _) = background(None);
        let run = ComponentId::new("run");
        background.start(run.clone(), long_round());
        until_held(&batches);

        // Stopped while W is held: W and shift go up at once, W first…
        background.stop(&run);
        let (_, events) = batches
            .recv_timeout(Duration::from_millis(200))
            .expect("the keys go up within 200 ms");
        assert_eq!(events, vec![KeyEvent::up(W), KeyEvent::up(SHIFT)]);
        // …and nothing after, the rest of that round neither.
        assert_eq!(sent_within(&batches, Duration::from_millis(300)), 0);
        assert!(failures.try_recv().is_err());
    }

    #[test]
    fn stop_all_cuts_a_long_round() {
        let (background, batches, _, _) = background(None);
        background.start(ComponentId::new("run"), long_round());
        until_held(&batches);

        let began = Instant::now();
        background.stop_all();
        let waited = began.elapsed();
        assert!(waited < Duration::from_millis(500), "{waited:?}");
        // The keys went up before it returned.
        let sent: Vec<Vec<KeyEvent>> = std::iter::from_fn(|| batches.try_recv().ok())
            .map(|(_, events)| events)
            .collect();
        assert_eq!(sent, vec![vec![KeyEvent::up(W), KeyEvent::up(SHIFT)]]);
    }

    /// A sender whose first send waits for `release`, at most a long time,
    /// after telling `entered` it is there.
    struct StuckSender {
        entered: Sender<()>,
        release: Mutex<Receiver<()>>,
    }

    impl InputSender for StuckSender {
        fn emit(&self, _events: &[KeyEvent]) -> Result<(), InputError> {
            let _ = self.entered.send(());
            let _ = self
                .release
                .lock()
                .unwrap()
                .recv_timeout(Duration::from_secs(10));
            Ok(())
        }
    }

    #[test]
    fn stop_all_waits_at_most_a_second() {
        // Loops that stop at once: it waits for their threads to end, and
        // no sender is left alive.
        let (background, batches, _, _) = background(None);
        background.start(ComponentId::new("a"), tapping(Q, 20));
        background.start(ComponentId::new("b"), tapping(W, 20));
        batches.recv_timeout(PATIENCE).expect("a round");
        let began = Instant::now();
        background.stop_all();
        assert!(
            began.elapsed() < Duration::from_millis(500),
            "{:?}",
            began.elapsed()
        );
        drop(background);
        while batches.try_recv().is_ok() {}
        assert_eq!(
            batches.try_recv(),
            Err(mpsc::TryRecvError::Disconnected),
            "every loop's sender was dropped with its thread"
        );

        // A loop stuck in a send: it gives up after a second.
        let (entered, inside) = mpsc::channel();
        let (release, released) = mpsc::channel::<()>();
        let released = Mutex::new(Some(released));
        let (failed, _failures) = mpsc::channel();
        let background = ThreadBackground::new(
            move || StuckSender {
                entered: entered.clone(),
                release: Mutex::new(released.lock().unwrap().take().expect("one loop")),
            },
            failed,
            Arc::new(|| {}),
        );
        background.start(ComponentId::new("stuck"), tapping(Q, 20));
        inside.recv_timeout(PATIENCE).expect("the send began");
        let began = Instant::now();
        background.stop_all();
        let waited = began.elapsed();
        assert!(waited >= Duration::from_millis(900), "{waited:?}");
        assert!(waited < Duration::from_millis(1500), "{waited:?}");
        // Let the thread go.
        drop(release);
    }

    /// Rounds that wake late, as `recv_timeout` does on Windows, keep their
    /// planned times: the delay does not add up round after round.
    #[test]
    fn late_rounds_keep_the_planned_times() {
        let t0 = Instant::now();
        let ms = Duration::from_millis;
        let mut schedule = Schedule::new(t0, ms(100));
        // The first round ends 9 ms in; the second starts 8 ms late and ends
        // 1 ms after; the third likewise.
        assert_eq!(schedule.after_round(t0 + ms(9)), t0 + ms(100));
        assert_eq!(schedule.after_round(t0 + ms(109)), t0 + ms(200));
        assert_eq!(schedule.after_round(t0 + ms(209)), t0 + ms(300));
    }

    /// A round longer than the period starts the next one as soon as it
    /// ends, and the rounds after it count from there, with no burst to
    /// catch up.
    #[test]
    fn a_long_round_starts_the_next_at_once() {
        let t0 = Instant::now();
        let ms = Duration::from_millis;
        let mut schedule = Schedule::new(t0, ms(100));
        assert_eq!(schedule.after_round(t0 + ms(250)), t0 + ms(250));
        assert_eq!(schedule.after_round(t0 + ms(260)), t0 + ms(350));
    }

    /// Every round first tries again what an earlier send could not let go.
    #[test]
    fn a_round_tries_again_what_did_not_go_up() {
        struct Tells(Sender<&'static str>);

        impl InputSender for Tells {
            fn emit(&self, _events: &[KeyEvent]) -> Result<(), InputError> {
                let _ = self.0.send("emit");
                Ok(())
            }

            fn retry(&self) -> Result<(), InputError> {
                let _ = self.0.send("retry");
                Ok(())
            }
        }

        let (says, said) = mpsc::channel();
        let (failed, _) = mpsc::channel();
        let background =
            ThreadBackground::new(move || Tells(says.clone()), failed, Arc::new(|| {}));
        background.start(ComponentId::new("farm"), tapping(Q, 20));
        for expected in ["retry", "emit", "retry", "emit"] {
            assert_eq!(said.recv_timeout(PATIENCE), Ok(expected));
        }
        background.stop_all();
    }
}
