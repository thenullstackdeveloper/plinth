import { createPointerPress } from "./pointerPress";

/** What the gestures on one button fire. */
export type GestureEvents = {
  /** The pointer lifted on the button before a long press fired. */
  onTap(): void;
  /** The pointer was held on the button for `longPressMs`. */
  onLongPress(): void;
  /** A hold that may become a long press began: its effect starts. */
  onLongPressStart(): void;
  /** That hold ended, by firing or not: its effect stops. */
  onLongPressEnd(): void;
};

/** The clock a gesture waits on: `setTimeout` and `clearTimeout` by default. */
export type GestureTimers = { set(fn: () => void, ms: number): number; clear(id: number): void };

/** The gestures of one button, fed with its pointers. */
export type Gesture = {
  /** A pointer went down on the button. */
  down(pointerId: number): void;
  /** A pointer that is down moved off the button. */
  left(pointerId: number): void;
  /** A pointer went up, over the button (`inside`) or not. */
  up(pointerId: number, inside: boolean): void;
  /** A pointer will never press: the browser took it, or a mouse left the button. */
  cancel(pointerId: number): void;
};

const browserTimers: GestureTimers = {
  set: (fn, ms) => window.setTimeout(fn, ms),
  clear: (id) => window.clearTimeout(id),
};

/**
 * Tells a tap from a long press on one button, for the pointer that went
 * down first on it (`createPointerPress` ignores the others). Without a
 * long press (`longPressMs: null`) it taps when that pointer lifts inside,
 * however long it was held. With one, the long press fires once the
 * pointer has been held `longPressMs`, and lifting after it fires nothing
 * more; lifting before is a tap. The long press does not fire if the
 * pointer left the button, was cancelled, or if `ignore()` says a drag
 * took it when the time comes; a drag's lift is no tap either. Pure: the
 * caller says what `inside` is and when a pointer left.
 */
export function createGesture(
  opts: { longPressMs: number | null; doubleTapMs: number | null; ignore(): boolean },
  events: GestureEvents,
  timers: GestureTimers = browserTimers,
): Gesture {
  const pointers = createPointerPress();
  /** The pointer whose gestures are being told, the first that went down. */
  let owner: number | null = null;
  /** The wait for the long press, while it runs. */
  let timer: number | null = null;
  /** The owner's press ended without a tap: a long press fired, or a drag took it. */
  let spent = false;

  /** Stops the wait for the long press, if it runs, and its effect. */
  const stopHold = () => {
    if (timer === null) return;
    timers.clear(timer);
    timer = null;
    events.onLongPressEnd();
  };

  return {
    down(pointerId) {
      pointers.down(pointerId);
      if (owner !== null) return;
      owner = pointerId;
      spent = false;
      const ms = opts.longPressMs;
      if (ms === null) return;
      events.onLongPressStart();
      timer = timers.set(() => {
        timer = null;
        events.onLongPressEnd();
        spent = true;
        if (opts.ignore()) return;
        events.onLongPress();
      }, ms);
    },
    left(pointerId) {
      if (pointerId === owner) stopHold();
    },
    up(pointerId, inside) {
      const tap = pointers.up(pointerId, inside);
      if (pointerId !== owner) return;
      owner = null;
      stopHold();
      if (tap && !spent) events.onTap();
    },
    cancel(pointerId) {
      pointers.cancel(pointerId);
      if (pointerId !== owner) return;
      owner = null;
      stopHold();
    },
  };
}
