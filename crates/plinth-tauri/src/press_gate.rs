//! The gate in front of the `press` command. A press holds the panel's lock
//! through the waits of its keys, up to the 3 seconds a press may take, so
//! another press made meanwhile would wait for the lock and send its keys
//! seconds late. The gate says whether a press that blocks the others is
//! running, outside the lock, so such a press is dropped at once instead.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;

/// Whether a press that blocks the others is running. It lives outside the panel's lock.
#[derive(Debug)]
pub struct PressGate {
    shut: AtomicBool,
}

impl PressGate {
    pub fn new() -> Self {
        Self {
            shut: AtomicBool::new(false),
        }
    }

    /// Runs `press` on the panel unless a press that blocks the others is running, and then
    /// answers `Ok(None)` at once, without taking the lock. Once it has the lock, `blocks`
    /// says whether this press blocks the others; if so, the gate stays shut until `press`
    /// returns, also when it fails. A poisoned lock is `Err` with its text.
    pub fn run<P, R>(
        &self,
        panel: &Mutex<P>,
        blocks: impl FnOnce(&P) -> bool,
        press: impl FnOnce(&mut P) -> R,
    ) -> Result<Option<R>, String> {
        if self.is_shut() {
            return Ok(None);
        }
        let mut panel = panel.lock().map_err(|e| e.to_string())?;
        // Declared after the lock's guard, so it opens the gate before the lock is let go: a
        // press already waiting for the lock cannot shut the gate and see it opened under it.
        let _opens = blocks(&panel).then(|| self.shut_until_dropped());
        Ok(Some(press(&mut panel)))
    }

    /// Whether a press that blocks the others is running. Asked without the panel.
    pub fn is_shut(&self) -> bool {
        self.shut.load(Ordering::SeqCst)
    }

    /// Shuts the gate until what it returns is dropped, which also happens when a press panics.
    fn shut_until_dropped(&self) -> OpensOnDrop<'_> {
        self.shut.store(true, Ordering::SeqCst);
        OpensOnDrop(&self.shut)
    }
}

/// Opens the gate when dropped.
struct OpensOnDrop<'a>(&'a AtomicBool);

impl Drop for OpensOnDrop<'_> {
    fn drop(&mut self) {
        self.0.store(false, Ordering::SeqCst);
    }
}

impl Default for PressGate {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use std::panic::{catch_unwind, AssertUnwindSafe};
    use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
    use std::sync::Arc;
    use std::thread::{self, JoinHandle};
    use std::time::Duration;

    type TestPanel = Arc<Mutex<Vec<&'static str>>>;
    type Outcome = Result<Option<&'static str>, String>;

    /// Long enough for a thread that does not wait to answer; a test waits this long only when
    /// something is wrong.
    const AT_ONCE: Duration = Duration::from_secs(1);

    /// A press running on another thread, stopped halfway until `release`.
    struct Held {
        release: Sender<()>,
        done: JoinHandle<Outcome>,
    }

    impl Held {
        /// Lets the press end and answers what `run` returned.
        fn finish(self) -> Outcome {
            let _ = self.release.send(());
            self.done.join().expect("the held press does not panic")
        }
    }

    /// Starts a press named `first` on another thread and returns once it runs, holding the
    /// panel's lock until it is released. If the test fails first, dropping `Held` releases it.
    fn hold(gate: &Arc<PressGate>, panel: &TestPanel, blocks: bool) -> Held {
        let (started, has_started) = mpsc::channel();
        let (release, released) = mpsc::channel::<()>();
        let (gate, panel) = (Arc::clone(gate), Arc::clone(panel));
        let done = thread::spawn(move || {
            gate.run(
                &panel,
                |_| blocks,
                |p| {
                    let _ = started.send(());
                    // Ends on `release` or when the test drops its sender.
                    let _ = released.recv();
                    p.push("first");
                    "first"
                },
            )
        });
        let held = Held { release, done };
        if has_started.recv_timeout(AT_ONCE).is_err() {
            let outcome = held.finish();
            panic!("the first press never ran: {outcome:?}");
        }
        held
    }

    /// A blocking press named `second` on another thread: its answer comes on the receiver.
    fn press_on_thread(gate: &Arc<PressGate>, panel: &TestPanel) -> Receiver<Outcome> {
        let (answer, answered) = mpsc::channel();
        let (gate, panel) = (Arc::clone(gate), Arc::clone(panel));
        thread::spawn(move || {
            let outcome = gate.run(
                &panel,
                |_| true,
                |p| {
                    p.push("second");
                    "second"
                },
            );
            let _ = answer.send(outcome);
        });
        answered
    }

    fn pressed(panel: &TestPanel) -> Vec<&'static str> {
        panel.lock().unwrap().clone()
    }

    #[test]
    fn a_press_is_dropped_while_a_blocking_press_runs() {
        let (gate, panel) = (Arc::new(PressGate::new()), TestPanel::default());
        let first = hold(&gate, &panel, true);
        let second = press_on_thread(&gate, &panel);
        let answer = second.recv_timeout(AT_ONCE);
        let first = first.finish();
        assert_eq!(answer, Ok(Ok(None)), "the second press is dropped at once");
        assert_eq!(first, Ok(Some("first")));
        assert_eq!(pressed(&panel), ["first"], "the second press never ran");
    }

    #[test]
    fn a_press_waits_while_a_non_blocking_press_runs() {
        let (gate, panel) = (Arc::new(PressGate::new()), TestPanel::default());
        let first = hold(&gate, &panel, false);
        let second = press_on_thread(&gate, &panel);
        let early = second.recv_timeout(Duration::from_millis(100));
        let first = first.finish();
        assert_eq!(
            early,
            Err(RecvTimeoutError::Timeout),
            "the second press waits for the first"
        );
        assert_eq!(first, Ok(Some("first")));
        assert_eq!(second.recv_timeout(AT_ONCE), Ok(Ok(Some("second"))));
        assert_eq!(pressed(&panel), ["first", "second"]);
    }

    /// Asked while the press holds the panel, which it does not wait for.
    #[test]
    fn it_is_shut_only_while_a_blocking_press_runs() {
        for blocks in [true, false] {
            let (gate, panel) = (Arc::new(PressGate::new()), TestPanel::default());
            assert!(!gate.is_shut(), "{blocks}");
            let first = hold(&gate, &panel, blocks);
            let shut = gate.is_shut();
            assert_eq!(first.finish(), Ok(Some("first")));
            assert_eq!(shut, blocks);
            assert!(!gate.is_shut(), "{blocks}");
        }
    }

    #[test]
    fn the_gate_opens_after_a_press() {
        let (gate, panel) = (PressGate::new(), Mutex::new(Vec::<&str>::new()));
        assert_eq!(gate.run(&panel, |_| true, |_| "first"), Ok(Some("first")));
        assert_eq!(gate.run(&panel, |_| true, |_| "second"), Ok(Some("second")));
    }

    #[test]
    fn the_gate_opens_after_a_press_that_panics() {
        let (gate, panel) = (PressGate::new(), Mutex::new(Vec::<&str>::new()));
        let panicked = catch_unwind(AssertUnwindSafe(|| -> Outcome {
            gate.run(&panel, |_| true, |_| panic!("the press panics"))
        }));
        assert!(panicked.is_err());
        let next = gate.run(&panel, |_| true, |_| "next");
        assert_ne!(next, Ok(None), "the gate is open again");
        assert!(next.is_err(), "the panic poisoned the lock: {next:?}");
    }
}
