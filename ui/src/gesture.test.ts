import { afterEach, beforeEach, expect, test, vi } from "vitest";

import { createGesture } from "./gesture";

beforeEach(() => {
  vi.useFakeTimers();
});

afterEach(() => {
  vi.useRealTimers();
});

/**
 * A button's gestures with `longPressMs` and `doubleTapMs`, recording what they fire in order;
 * `dragging` is what `ignore()` answers, and `repeat` whether the button repeats.
 */
function button(longPressMs: number | null, dragging = () => false, doubleTapMs: number | null = null, repeat = false) {
  const fired: string[] = [];
  const gesture = createGesture(
    { longPressMs, doubleTapMs, repeat, ignore: dragging },
    {
      onTap: () => fired.push("tap"),
      onLongPress: () => fired.push("longPress"),
      onDoubleTap: () => fired.push("doubleTap"),
      onLongPressStart: () => fired.push("start"),
      onLongPressEnd: () => fired.push("end"),
      onRepeatStart: () => fired.push("repeatStart"),
      onRepeatEnd: () => fired.push("repeatEnd"),
    },
  );
  return { gesture, fired };
}

/** A button that repeats: no long press and no double tap, as Rust allows it. */
function repeatButton() {
  return button(null, () => false, null, true);
}

/** A tap of pointer `id`: down and up inside. */
function tap(gesture: ReturnType<typeof button>["gesture"], id = 1) {
  gesture.down(id);
  gesture.up(id, true);
}

test("a button without gestures never fires a long press", () => {
  const { gesture, fired } = button(null);
  gesture.down(1);
  vi.advanceTimersByTime(1500);
  expect(fired).toEqual([]);
  gesture.up(1, true);
  expect(fired).toEqual(["tap"]);
});

test("a lift before the threshold is a tap", () => {
  const { gesture, fired } = button(500);
  gesture.down(1);
  vi.advanceTimersByTime(499);
  gesture.up(1, true);
  expect(fired).toEqual(["start", "end", "tap"]);
  // Nothing comes after the lift.
  vi.advanceTimersByTime(1000);
  expect(fired).toEqual(["start", "end", "tap"]);
});

test("the long press fires at the threshold", () => {
  const { gesture, fired } = button(500);
  gesture.down(1);
  vi.advanceTimersByTime(499);
  expect(fired).toEqual(["start"]);
  vi.advanceTimersByTime(1);
  expect(fired).toEqual(["start", "end", "longPress"]);
  // Lifting after it fires nothing more.
  gesture.up(1, true);
  expect(fired).toEqual(["start", "end", "longPress"]);
});

test("a drag cancels the long press", () => {
  let dragging = false;
  const { gesture, fired } = button(500, () => dragging);
  gesture.down(1);
  vi.advanceTimersByTime(200);
  dragging = true;
  vi.advanceTimersByTime(300);
  expect(fired).toEqual(["start", "end"]);
  // The lift that ends the drag is no tap either.
  gesture.up(1, true);
  expect(fired).toEqual(["start", "end"]);
});

test("leaving the button cancels the long press", () => {
  const { gesture, fired } = button(500);
  gesture.down(1);
  vi.advanceTimersByTime(300);
  gesture.left(1);
  expect(fired).toEqual(["start", "end"]);
  vi.advanceTimersByTime(200);
  expect(fired).toEqual(["start", "end"]);
  // The tap is still decided by where it lifts.
  gesture.up(1, true);
  expect(fired).toEqual(["start", "end", "tap"]);
});

test("a cancelled pointer fires nothing", () => {
  const { gesture, fired } = button(500);
  gesture.down(1);
  gesture.cancel(1);
  vi.advanceTimersByTime(600);
  gesture.up(1, true);
  // Only the hold it started, and ended: no long press, no tap.
  expect(fired).toEqual(["start", "end"]);
});

test("only the pointer that went down first holds the button", () => {
  const { gesture, fired } = button(500);
  gesture.down(1);
  vi.advanceTimersByTime(300);
  // A second finger neither restarts the hold nor leaves for the first.
  gesture.down(2);
  gesture.left(2);
  gesture.up(2, true);
  vi.advanceTimersByTime(200);
  expect(fired).toEqual(["start", "end", "longPress"]);
  gesture.up(1, true);
  expect(fired).toEqual(["start", "end", "longPress"]);
});

test("a lift outside the button is no tap", () => {
  const { gesture, fired } = button(500);
  gesture.down(1);
  gesture.up(1, false);
  expect(fired).toEqual(["start", "end"]);
});

test("two taps in time are a double tap", () => {
  const { gesture, fired } = button(null, undefined, 300);
  tap(gesture);
  vi.advanceTimersByTime(299);
  tap(gesture);
  expect(fired).toEqual(["doubleTap"]);
  // The first tap never comes after it.
  vi.advanceTimersByTime(1000);
  expect(fired).toEqual(["doubleTap"]);
});

test("a single tap waits for the double tap", () => {
  const { gesture, fired } = button(null, undefined, 300);
  tap(gesture);
  vi.advanceTimersByTime(299);
  expect(fired).toEqual([]);
  vi.advanceTimersByTime(1);
  expect(fired).toEqual(["tap"]);
  // A tap after the window waits again, and is a tap of its own.
  tap(gesture);
  vi.advanceTimersByTime(300);
  expect(fired).toEqual(["tap", "tap"]);
});

test("a button without double tap does not wait", () => {
  const { gesture, fired } = button(null, undefined, null);
  tap(gesture);
  expect(fired).toEqual(["tap"]);
  // Two quick taps are two taps.
  vi.advanceTimersByTime(100);
  tap(gesture);
  expect(fired).toEqual(["tap", "tap"]);
});

test("a long press still fires on a button with both", () => {
  const { gesture, fired } = button(500, undefined, 300);
  gesture.down(1);
  vi.advanceTimersByTime(500);
  expect(fired).toEqual(["start", "end", "longPress"]);
  // Its lift is no tap, so nothing waits for a second one.
  gesture.up(1, true);
  vi.advanceTimersByTime(1000);
  expect(fired).toEqual(["start", "end", "longPress"]);
  // A quick tap on it waits for the double tap, and two make one.
  tap(gesture);
  vi.advanceTimersByTime(300);
  tap(gesture);
  tap(gesture);
  expect(fired).toEqual(["start", "end", "longPress", "start", "end", "tap", "start", "end", "start", "end", "doubleTap"]);
});

test("the lift of a drag is no tap on a double-tap button", () => {
  let dragging = false;
  const { gesture, fired } = button(null, () => dragging, 300);
  gesture.down(1);
  dragging = true;
  gesture.up(1, true);
  // The drag ended by the time a tap would come: still none.
  dragging = false;
  vi.advanceTimersByTime(1000);
  expect(fired).toEqual([]);
});

test("a cancelled second press keeps the first tap", () => {
  const { gesture, fired } = button(null, undefined, 300);
  tap(gesture);
  gesture.down(1);
  gesture.cancel(1);
  vi.advanceTimersByTime(300);
  expect(fired).toEqual(["tap"]);
});

test("a repeat starts on down and ends on lift", () => {
  const { gesture, fired } = repeatButton();
  gesture.down(1);
  // It starts as the pointer goes down, and holding it fires nothing more.
  expect(fired).toEqual(["repeatStart"]);
  vi.advanceTimersByTime(2000);
  expect(fired).toEqual(["repeatStart"]);
  // Another pointer on it neither starts nor ends it.
  gesture.down(2);
  gesture.up(2, true);
  expect(fired).toEqual(["repeatStart"]);
  // The lift ends it, and is no tap.
  gesture.up(1, true);
  expect(fired).toEqual(["repeatStart", "repeatEnd"]);
  vi.advanceTimersByTime(1000);
  expect(fired).toEqual(["repeatStart", "repeatEnd"]);
  // A lift outside ends it too, once per start.
  gesture.down(3);
  gesture.up(3, false);
  gesture.cancel(3);
  expect(fired).toEqual(["repeatStart", "repeatEnd", "repeatStart", "repeatEnd"]);
});

test("leaving the button ends a repeat", () => {
  const { gesture, fired } = repeatButton();
  gesture.down(1);
  gesture.left(1);
  expect(fired).toEqual(["repeatStart", "repeatEnd"]);
  // Moving and lifting after fire nothing more.
  gesture.left(1);
  gesture.up(1, true);
  expect(fired).toEqual(["repeatStart", "repeatEnd"]);
});

test("a cancelled pointer ends a repeat", () => {
  const { gesture, fired } = repeatButton();
  gesture.down(1);
  gesture.cancel(1);
  expect(fired).toEqual(["repeatStart", "repeatEnd"]);
  gesture.cancel(1);
  gesture.up(1, true);
  expect(fired).toEqual(["repeatStart", "repeatEnd"]);
  // A new press starts it again.
  gesture.down(4);
  expect(fired).toEqual(["repeatStart", "repeatEnd", "repeatStart"]);
});
