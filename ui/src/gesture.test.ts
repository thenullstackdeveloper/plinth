import { afterEach, beforeEach, expect, test, vi } from "vitest";

import { createGesture } from "./gesture";

beforeEach(() => {
  vi.useFakeTimers();
});

afterEach(() => {
  vi.useRealTimers();
});

/** A button's gestures with `longPressMs`, recording what they fire in order; `dragging` is what `ignore()` answers. */
function button(longPressMs: number | null, dragging = () => false) {
  const fired: string[] = [];
  const gesture = createGesture(
    { longPressMs, doubleTapMs: null, ignore: dragging },
    {
      onTap: () => fired.push("tap"),
      onLongPress: () => fired.push("longPress"),
      onLongPressStart: () => fired.push("start"),
      onLongPressEnd: () => fired.push("end"),
    },
  );
  return { gesture, fired };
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
