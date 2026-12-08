import { createPointerPress } from "./pointerPress";

/** What the gestures on one button fire. */
export type GestureEvents = {
  /** The pointer lifted on the button before a long press fired. */
  onTap(): void;
  /** The pointer was held on the button for `longPressMs`. */
  onLongPress(): void;
  /** A second tap came within `doubleTapMs` of the first: neither is a tap. */
  onDoubleTap(): void;
  /** A hold that may become a long press began: its effect starts. */
  onLongPressStart(): void;
  /** That hold ended, by firing or not: its effect stops. */
  onLongPressEnd(): void;
  /** On a button that repeats, the pointer went down: its keys start going out. */
  onRepeatStart(): void;
  /** That pointer lifted, left the button or was cancelled: they stop. Once per start. */
  onRepeatEnd(): void;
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
 * Tells a tap from a long press and a double tap on one button, for the
 * pointer that went down first on it (`createPointerPress` ignores the
 * others). Without a long press (`longPressMs: null`) a press is a tap when
 * that pointer lifts inside, however long it was held. With one, the long
 * press fires once the pointer has been held `longPressMs`, and lifting
 * after it fires nothing more; lifting before is a tap. The long press does
 * not fire if the pointer left the button, was cancelled, or if `ignore()`
 * says a drag took it when the time comes; a lift `ignore()` says a drag
 * took is no tap either. Without a double tap (`doubleTapMs: null`) the tap
 * fires at the lift. With one, it waits `doubleTapMs` from the lift: a
 * second tap before that is the double tap, and neither is a tap; none, and
 * the first tap fires then. On a button that repeats (`repeat`), which has
 * neither, the pointer going down starts the repeat at once, and its lift,
 * inside or not, leaving the button or a cancel ends it, once; it is never
 * a tap. Pure: the caller says what `inside` is and when a pointer left.
 */
export function createGesture(
  opts: { longPressMs: number | null; doubleTapMs: number | null; repeat: boolean; ignore(): boolean },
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
  /** The wait for a second tap after a first one, while it runs. */
  let pending: number | null = null;
  /** The owner's press started a repeat that has not ended. */
  let repeating = false;

  /** A tap: at once without a double tap; with one, the double tap if a first tap waits, else it waits. */
  const tapped = () => {
    const ms = opts.doubleTapMs;
    if (ms === null) {
      events.onTap();
      return;
    }
    if (pending !== null) {
      timers.clear(pending);
      pending = null;
      events.onDoubleTap();
      return;
    }
    pending = timers.set(() => {
      pending = null;
      events.onTap();
    }, ms);
  };

  /** Stops the wait for the long press, if it runs, and its effect. */
  const stopHold = () => {
    if (timer === null) return;
    timers.clear(timer);
    timer = null;
    events.onLongPressEnd();
  };

  /** Ends the repeat, if it runs. */
  const stopRepeat = () => {
    if (!repeating) return;
    repeating = false;
    events.onRepeatEnd();
  };

  return {
    down(pointerId) {
      pointers.down(pointerId);
      if (owner !== null) return;
      owner = pointerId;
      spent = false;
      if (opts.repeat) {
        // Its lift is never a tap.
        spent = true;
        repeating = true;
        events.onRepeatStart();
        return;
      }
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
      if (pointerId !== owner) return;
      stopHold();
      stopRepeat();
    },
    up(pointerId, inside) {
      const tap = pointers.up(pointerId, inside);
      if (pointerId !== owner) return;
      owner = null;
      stopHold();
      stopRepeat();
      if (tap && !spent && !opts.ignore()) tapped();
    },
    cancel(pointerId) {
      pointers.cancel(pointerId);
      if (pointerId !== owner) return;
      owner = null;
      stopHold();
      stopRepeat();
    },
  };
}
