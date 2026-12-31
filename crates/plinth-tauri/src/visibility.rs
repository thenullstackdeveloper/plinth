//! Not drawing the panel while nobody can see it. The displays off, the
//! session locked, the panel minimized or taken off this computer are each a
//! reason ([`Unseen`]) to hide its webview, which stops everything that moves in
//! it; without any reason left it is shown again. In doubt, it is drawn.
//!
//! Taking note of a notice and acting on it are apart, and neither takes the
//! panel's lock, which a press may hold for the waits of its steps.
//!
//! The first two are told to the window guard too, which moves no window while
//! nobody can see it ([`pause_for`]).

use std::sync::{Arc, Mutex, PoisonError};
use std::time::Instant;

use plinth_application::{InputSender, KeyHub, ScreenNotice, ScreenWatcher};
use plinth_infra::window_guard::Pause;
use tauri::{AppHandle, Manager, Runtime};

use crate::commands::Sender;

/// The screen watcher of the running platform. Only Windows has a real one;
/// elsewhere the panel is always drawn.
#[cfg(target_os = "windows")]
pub type ScreenWatcherImpl = plinth_infra::screen_watch::WindowsScreenWatcher;
#[cfg(not(target_os = "windows"))]
pub type ScreenWatcherImpl = plinth_infra::screen_watch::NoopScreenWatcher;

/// Why nobody can see the panel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unseen {
    DisplaysOff,
    Locked,
    Minimized,
    /// The user took it off this computer.
    TurnedOff,
}

/// The reasons there are now not to draw the panel, and what is left to do
/// about them.
#[derive(Debug, Default)]
pub struct Visibility {
    displays_off: bool,
    locked: bool,
    minimized: bool,
    turned_off: bool,
    pending: Option<bool>,
}

impl Visibility {
    /// Takes note that `why` holds, or no longer does.
    ///
    /// Hiding is left to do only when the first reason comes. Showing is
    /// left to do on every notice that finds the panel seen, even if it was
    /// already shown: a webview that failed to show says nothing.
    pub fn set(&mut self, why: Unseen, on: bool) {
        let was_seen = self.seen();
        match why {
            Unseen::DisplaysOff => self.displays_off = on,
            Unseen::Locked => self.locked = on,
            Unseen::Minimized => self.minimized = on,
            Unseen::TurnedOff => self.turned_off = on,
        }
        if self.seen() {
            self.pending = Some(true);
        } else if was_seen {
            self.pending = Some(false);
        }
    }

    /// Whether the panel is to be drawn: there is no reason not to.
    pub fn seen(&self) -> bool {
        !(self.displays_off || self.locked || self.minimized || self.turned_off)
    }

    /// Whether to show the panel (`true`) or hide it, if there is anything
    /// left to do, which is taken as done.
    pub fn take_pending(&mut self) -> Option<bool> {
        self.pending.take()
    }

    /// Leaves `seen`, which could not be done, for the next notice, unless
    /// one has already said something newer.
    fn put_back(&mut self, seen: bool) {
        self.pending.get_or_insert(seen);
    }
}

/// Does what `state` has pending, one call at a time, until nothing is: the
/// last notice always wins. What `apply` cannot do is said and waits for the
/// next notice.
pub fn settle(
    state: &Mutex<Visibility>,
    turn: &Mutex<()>,
    apply: impl Fn(bool) -> Result<(), String>,
) {
    let _turn = turn.lock().unwrap_or_else(PoisonError::into_inner);
    let state = || state.lock().unwrap_or_else(PoisonError::into_inner);
    loop {
        let Some(seen) = state().take_pending() else {
            return;
        };
        if let Err(e) = apply(seen) {
            let what = if seen { "show" } else { "hide" };
            eprintln!("plinth: could not {what} what the panel draws: {e}");
            state().put_back(seen);
            return;
        }
    }
}

/// Starts `watcher` and calls `on_change` with what each notice changes. If
/// it does not start, the panel is always drawn.
pub fn watch_screens(
    watcher: &dyn ScreenWatcher,
    on_change: impl Fn(Unseen, bool) + Send + 'static,
) {
    let on_notice = Box::new(move |notice| match notice {
        ScreenNotice::DisplaysOff(off) => on_change(Unseen::DisplaysOff, off),
        ScreenNotice::Locked(locked) => on_change(Unseen::Locked, locked),
        // Somebody is looking: a notice that was lost must not leave the
        // panel hidden.
        ScreenNotice::Connected => {
            on_change(Unseen::DisplaysOff, false);
            on_change(Unseen::Locked, false);
        }
    });
    if let Err(e) = watcher.watch(on_notice) {
        eprintln!("plinth: the panel will be drawn even when nobody sees it: {e}");
    }
}

/// The [`Visibility`] of the panel, managed by the app, and the turn to act
/// on it.
#[derive(Default)]
pub(crate) struct PanelVisibility {
    state: Mutex<Visibility>,
    turn: Mutex<()>,
}

/// Tells `pause` that `why` holds, or no longer does, if it is of the displays:
/// with the panel minimized or turned off the windows on them are seen.
pub fn pause_for(pause: &Pause, why: Unseen, on: bool, now: Instant) {
    match why {
        Unseen::DisplaysOff => pause.displays_off(on, now),
        Unseen::Locked => pause.locked(on, now),
        Unseen::Minimized | Unseen::TurnedOff => {}
    }
}

/// With the session unlocked, the keys no panel could let go are tried again: the
/// system takes none while it is locked. Nothing else tries them.
pub fn retry_if_unlocked<I: InputSender>(hub: &KeyHub<I>, why: Unseen, on: bool) {
    if why != Unseen::Locked || on {
        return;
    }
    if let Err(e) = hub.retry_all() {
        eprintln!("plinth: a key could not be let go with the session unlocked: {e}");
    }
}

/// Takes note that `why` holds, or no longer does, and shows or hides what
/// the panel draws on a thread of its own, so whoever tells never waits.
pub(crate) fn on_change<R: Runtime>(app: &AppHandle<R>, why: Unseen, on: bool) {
    pause_for(&app.state::<Arc<Pause>>(), why, on, Instant::now());
    app.state::<PanelVisibility>()
        .state
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .set(why, on);
    let app = app.clone();
    std::thread::spawn(move || {
        retry_if_unlocked(&app.state::<Arc<KeyHub<Sender>>>(), why, on);
        let visibility = app.state::<PanelVisibility>();
        settle(&visibility.state, &visibility.turn, |seen| {
            let window = app
                .get_webview_window("main")
                .ok_or("the panel window is gone")?;
            // The webview and not the window: `WebviewWindow::hide` would
            // take the panel off the screen.
            let webview: &tauri::Webview<R> = window.as_ref();
            if seen { webview.show() } else { webview.hide() }.map_err(|e| e.to_string())
        });
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use plinth_application::testing::{FailingScreenWatcher, FakeKeyboard, FakeScreenWatcher};
    use plinth_application::{DeviceId, KeyEvent, PanelId, ScreenNotice};
    use plinth_domain::ScanCode;
    use std::cell::RefCell;
    use std::sync::mpsc;
    use std::sync::Arc;
    use std::time::Duration;

    const ALL: [Unseen; 4] = [
        Unseen::DisplaysOff,
        Unseen::Locked,
        Unseen::Minimized,
        Unseen::TurnedOff,
    ];

    /// What is applied when there is nothing to apply.
    const NOTHING: [bool; 0] = [];

    /// The limit of what another thread does at once.
    const SOON: Duration = Duration::from_secs(5);
    /// How long to wait before saying that something did not happen.
    const QUIET: Duration = Duration::from_millis(200);

    /// What `settle` applies to `state`, in order, when nothing fails.
    fn settled(state: &Mutex<Visibility>) -> Vec<bool> {
        let applied = RefCell::new(Vec::new());
        settle(state, &Mutex::new(()), |seen| {
            applied.borrow_mut().push(seen);
            Ok(())
        });
        applied.into_inner()
    }

    #[test]
    fn the_windows_wait_with_the_displays_off_or_the_session_locked() {
        use plinth_infra::window_guard::QUIET;
        let now = Instant::now();
        for (why, waits) in [
            (Unseen::DisplaysOff, true),
            (Unseen::Locked, true),
            (Unseen::Minimized, false),
            (Unseen::TurnedOff, false),
        ] {
            let pause = Pause::default();
            pause_for(&pause, why, true, now);
            // Longer than any wait: it is for as long as it holds.
            assert_eq!(pause.clear(now + QUIET * 10), !waits, "{why:?}");

            pause_for(&pause, why, false, now);
            assert_eq!(pause.clear(now), !waits, "{why:?}: no longer");
            assert!(pause.clear(now + QUIET), "{why:?}: no longer");
        }

        // Each has its own say: the end of one is not that of the other.
        let pause = Pause::default();
        pause_for(&pause, Unseen::DisplaysOff, true, now);
        pause_for(&pause, Unseen::Locked, false, now);
        assert!(!pause.clear(now + QUIET * 10));
    }

    #[test]
    fn it_starts_seen_with_nothing_pending() {
        let mut visibility = Visibility::default();

        assert!(visibility.seen());
        assert_eq!(visibility.take_pending(), None);
    }

    #[test]
    fn one_reason_is_enough_to_hide_it() {
        for why in ALL {
            let mut visibility = Visibility::default();

            visibility.set(why, true);

            assert!(!visibility.seen(), "{why:?}");
            assert_eq!(visibility.take_pending(), Some(false), "{why:?}");
            assert_eq!(visibility.take_pending(), None, "{why:?}: taken once");
        }
    }

    #[test]
    fn it_shows_only_when_no_reason_is_left() {
        // Every order of the four: there were three before the panel could be
        // turned off.
        let all = 0..ALL.len();
        let orders: Vec<[usize; 4]> = all
            .clone()
            .flat_map(|a| all.clone().map(move |b| [a, b]))
            .flat_map(|[a, b]| (0..ALL.len()).map(move |c| [a, b, c]))
            .filter(|[a, b, c]| a != b && a != c && b != c)
            .map(|[a, b, c]| [a, b, c, 6 - a - b - c])
            .collect();
        assert_eq!(orders.len(), 24);
        for order in orders {
            let mut visibility = Visibility::default();
            for why in ALL {
                visibility.set(why, true);
            }
            assert_eq!(visibility.take_pending(), Some(false));

            let [first, second, third, last] = order.map(|i| ALL[i]);
            for why in [first, second, third] {
                visibility.set(why, false);
                assert!(!visibility.seen(), "{order:?}: without {why:?}");
                assert_eq!(visibility.take_pending(), None, "{order:?}: {why:?}");
            }
            visibility.set(last, false);

            assert!(visibility.seen(), "{order:?}");
            assert_eq!(visibility.take_pending(), Some(true), "{order:?}");
            assert_eq!(visibility.take_pending(), None, "{order:?}: taken once");
        }
    }

    #[test]
    fn turned_off_and_unlocked_stays_hidden() {
        let watcher = FakeScreenWatcher::default();
        let (state, _changes) = watched(&watcher);
        state.lock().unwrap().set(Unseen::TurnedOff, true);
        assert_eq!(settled(&state), [false]);

        // Locked and unlocked, the displays off and on, or whoever connects.
        for notice in [
            ScreenNotice::Locked(true),
            ScreenNotice::Locked(false),
            ScreenNotice::DisplaysOff(true),
            ScreenNotice::DisplaysOff(false),
            ScreenNotice::Connected,
        ] {
            watcher.send(notice);
            assert!(!state.lock().unwrap().seen(), "{notice:?}");
            assert_eq!(settled(&state), NOTHING, "{notice:?}");
        }

        // Turned on with the session locked, it waits for that too.
        watcher.send(ScreenNotice::Locked(true));
        state.lock().unwrap().set(Unseen::TurnedOff, false);
        assert_eq!(settled(&state), NOTHING);
        watcher.send(ScreenNotice::Locked(false));
        assert!(state.lock().unwrap().seen());
        assert_eq!(settled(&state), [true]);
    }

    #[test]
    fn a_reason_twice_hides_once() {
        let mut visibility = Visibility::default();

        visibility.set(Unseen::DisplaysOff, true);
        visibility.set(Unseen::DisplaysOff, true);
        assert_eq!(visibility.take_pending(), Some(false));
        assert_eq!(visibility.take_pending(), None);

        visibility.set(Unseen::DisplaysOff, true);
        assert_eq!(visibility.take_pending(), None, "it was hidden already");

        // Reasons are not counted: one notice takes away what two gave.
        visibility.set(Unseen::DisplaysOff, false);
        assert!(visibility.seen());
        assert_eq!(visibility.take_pending(), Some(true));
    }

    #[test]
    fn every_way_back_shows_again() {
        let mut visibility = Visibility::default();
        for why in ALL {
            // Shown already, and shown again all the same: the time before
            // may have failed without a word.
            for _ in 0..2 {
                visibility.set(why, false);
                assert!(visibility.seen(), "{why:?}");
                assert_eq!(visibility.take_pending(), Some(true), "{why:?}");
                assert_eq!(visibility.take_pending(), None, "{why:?}: taken once");
            }
        }
    }

    #[test]
    fn a_notice_undone_before_it_is_applied_ends_seen() {
        let state = Mutex::new(Visibility::default());

        state.lock().unwrap().set(Unseen::DisplaysOff, true);
        state.lock().unwrap().set(Unseen::DisplaysOff, false);

        assert!(state.lock().unwrap().seen());
        assert_eq!(settled(&state), [true]);
        assert_eq!(settled(&state), NOTHING, "nothing is left");
    }

    #[test]
    fn what_could_not_be_applied_waits_for_the_next_notice() {
        let turn = Mutex::new(());
        // The next notice is one more reason, or the way back.
        for (why, on, then) in [
            (Unseen::Locked, true, false),
            (Unseen::DisplaysOff, false, true),
        ] {
            let state = Mutex::new(Visibility::default());
            state.lock().unwrap().set(Unseen::DisplaysOff, true);

            let tried = RefCell::new(Vec::new());
            settle(&state, &turn, |seen| {
                tried.borrow_mut().push(seen);
                Err("the view is gone".into())
            });
            assert_eq!(tried.into_inner(), [false], "tried once, not in a loop");

            state.lock().unwrap().set(why, on);
            assert_eq!(settled(&state), [then], "after {why:?} {on}");
            assert_eq!(settled(&state), NOTHING, "nothing is left");
        }
    }

    #[test]
    fn a_failure_does_not_undo_a_newer_notice() {
        let state = Mutex::new(Visibility::default());
        state.lock().unwrap().set(Unseen::DisplaysOff, true);

        settle(&state, &Mutex::new(()), |_| {
            // The displays come back while it is being hidden.
            state.lock().unwrap().set(Unseen::DisplaysOff, false);
            Err("the view is gone".into())
        });

        assert_eq!(settled(&state), [true]);
    }

    #[test]
    fn the_last_notice_wins() {
        let state = Mutex::new(Visibility::default());
        let turn = Mutex::new(());
        let applied = Mutex::new(Vec::new());
        let (hiding, is_hiding) = mpsc::channel();
        let (go_on, may_go_on) = mpsc::channel::<()>();
        let (ended, has_ended) = mpsc::channel();

        state.lock().unwrap().set(Unseen::DisplaysOff, true);
        std::thread::scope(|scope| {
            // Owned here, so a failure below lets the first thread go on.
            let go_on = go_on;
            let (state, turn, applied) = (&state, &turn, &applied);
            // The first notice is being applied, and takes its time.
            scope.spawn(move || {
                settle(state, turn, |seen| {
                    if !seen {
                        let _ = hiding.send(());
                        let _ = may_go_on.recv_timeout(SOON);
                    }
                    applied.lock().unwrap().push(seen);
                    Ok(())
                });
            });
            is_hiding.recv_timeout(SOON).expect("it is being hidden");

            // The second one comes meanwhile. Whoever brings it does not wait
            // to write it down.
            state
                .try_lock()
                .expect("the state is free while it is applied")
                .set(Unseen::DisplaysOff, false);
            scope.spawn(move || {
                settle(state, turn, |seen| {
                    applied.lock().unwrap().push(seen);
                    Ok(())
                });
                let _ = ended.send(());
            });

            // It is not applied before the first one, which would then hide
            // the panel for good.
            let _ = has_ended.recv_timeout(QUIET);
            assert_eq!(*applied.lock().unwrap(), NOTHING, "it waits its turn");
            go_on.send(()).expect("the first is still waiting");
        });

        assert_eq!(*applied.lock().unwrap(), [false, true]);
        assert!(state.lock().unwrap().seen());
        assert_eq!(settled(&state), NOTHING, "nothing is left");
    }

    /// Watches `watcher` and keeps in a `Visibility` what it says, and in the
    /// channel every change.
    fn watched(
        watcher: &dyn ScreenWatcher,
    ) -> (Arc<Mutex<Visibility>>, mpsc::Receiver<(Unseen, bool)>) {
        let state = Arc::new(Mutex::new(Visibility::default()));
        let (said, changes) = mpsc::channel();
        let written = Arc::clone(&state);
        watch_screens(watcher, move |why, on| {
            written.lock().unwrap().set(why, on);
            let _ = said.send((why, on));
        });
        (state, changes)
    }

    #[test]
    fn a_connection_clears_displays_and_lock() {
        let watcher = FakeScreenWatcher::default();
        let (state, changes) = watched(&watcher);

        for (notice, change) in [
            (
                ScreenNotice::DisplaysOff(false),
                (Unseen::DisplaysOff, false),
            ),
            (ScreenNotice::DisplaysOff(true), (Unseen::DisplaysOff, true)),
            (ScreenNotice::Locked(false), (Unseen::Locked, false)),
            (ScreenNotice::Locked(true), (Unseen::Locked, true)),
        ] {
            watcher.send(notice);
            assert_eq!(changes.try_iter().collect::<Vec<_>>(), [change]);
        }
        assert!(!state.lock().unwrap().seen());

        watcher.send(ScreenNotice::Connected);
        assert!(state.lock().unwrap().seen());
        assert_eq!(settled(&state), [true]);

        // A panel that is minimized stays so, whoever connects.
        state.lock().unwrap().set(Unseen::Minimized, true);
        watcher.send(ScreenNotice::Connected);
        assert!(!state.lock().unwrap().seen());
    }

    #[test]
    fn without_notices_the_panel_stays_seen() {
        let watcher = FailingScreenWatcher::default();

        let (state, changes) = watched(&watcher);

        assert_eq!(watcher.calls(), 1);
        assert_eq!(changes.try_iter().collect::<Vec<_>>(), []);
        assert!(state.lock().unwrap().seen());
        assert_eq!(settled(&state), NOTHING);
    }

    /// By whatever way the system says that somebody is back, and for nothing else.
    #[test]
    fn unlocking_the_session_tries_again_what_did_not_go_up() {
        let w = ScanCode(17);
        let after = |notices: &[ScreenNotice]| {
            let keyboard = FakeKeyboard::new();
            let hub = KeyHub::new(keyboard.clone());
            let device = PanelId::Device(DeviceId::new(&"0a".repeat(16)).unwrap());
            let sender = hub.sender(device);
            sender.emit(&[KeyEvent::down(w)]).unwrap();
            keyboard.refuse_next(0);
            sender.emit(&[KeyEvent::up(w)]).unwrap_err();
            let watcher = FakeScreenWatcher::default();
            let of_watcher = Arc::clone(&hub);
            watch_screens(&watcher, move |why, on| {
                retry_if_unlocked(&of_watcher, why, on)
            });
            for notice in notices {
                watcher.send(*notice);
            }
            keyboard.down()
        };
        for nothing in [
            &[][..],
            &[ScreenNotice::Locked(true)],
            &[
                ScreenNotice::DisplaysOff(true),
                ScreenNotice::DisplaysOff(false),
            ],
        ] {
            assert_eq!(after(nothing), [w.0], "{nothing:?}");
        }
        for back in [
            &[ScreenNotice::Locked(true), ScreenNotice::Locked(false)][..],
            &[ScreenNotice::Locked(true), ScreenNotice::Connected],
        ] {
            assert!(after(back).is_empty(), "{back:?}");
        }
    }
}
