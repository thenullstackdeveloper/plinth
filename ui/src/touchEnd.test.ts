import { afterEach, beforeEach, expect, test, vi } from "vitest";

import { createTouchEnd } from "./touchEnd";

beforeEach(() => {
  vi.useFakeTimers();
});

afterEach(() => {
  vi.useRealTimers();
});

test("the last finger up sends once after 100 ms", () => {
  const send = vi.fn();
  const fingers = createTouchEnd(send);
  fingers.down(1);
  fingers.down(2);

  // One finger is still on the panel.
  fingers.up(1);
  vi.advanceTimersByTime(100);
  expect(send).not.toHaveBeenCalled();

  fingers.up(2);
  vi.advanceTimersByTime(99);
  expect(send).not.toHaveBeenCalled();
  vi.advanceTimersByTime(1);
  expect(send).toHaveBeenCalledTimes(1);

  vi.advanceTimersByTime(1000);
  expect(send).toHaveBeenCalledTimes(1);
});

test("a new finger cancels the pending send", () => {
  const send = vi.fn();
  const fingers = createTouchEnd(send);
  fingers.down(1);
  fingers.up(1);
  vi.advanceTimersByTime(50);

  fingers.down(2);
  vi.advanceTimersByTime(1000);
  expect(send).not.toHaveBeenCalled();

  fingers.up(2);
  vi.advanceTimersByTime(100);
  expect(send).toHaveBeenCalledTimes(1);
});
