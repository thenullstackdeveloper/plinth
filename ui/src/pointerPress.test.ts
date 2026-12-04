import { expect, test } from "vitest";

import { createPointerPress } from "./pointerPress";

test("a pointer that goes up inside presses once", () => {
  const button = createPointerPress();
  button.down(1);
  expect(button.up(1, true)).toBe(true);
  // The same lift seen again presses nothing more.
  expect(button.up(1, true)).toBe(false);
});

test("going up outside does not press", () => {
  const button = createPointerPress();
  button.down(1);
  expect(button.up(1, false)).toBe(false);
});

test("a cancelled pointer does not press", () => {
  const button = createPointerPress();
  button.down(1);
  button.cancel(1);
  expect(button.up(1, true)).toBe(false);
});

test("a second finger on a held button is ignored", () => {
  const button = createPointerPress();
  button.down(1);
  button.down(2);
  expect(button.up(2, true)).toBe(false);
  expect(button.up(1, true)).toBe(true);
});

test("after the owner goes up a new touch presses again", () => {
  const button = createPointerPress();
  button.down(1);
  expect(button.up(1, true)).toBe(true);
  button.down(2);
  expect(button.up(2, true)).toBe(true);
});

test("a pointer released elsewhere does not block the next one", () => {
  const button = createPointerPress();
  // A mouse that leaves the button while held is cancelled, as `pointerleave` does.
  button.down(1);
  button.cancel(1);
  button.down(2);
  expect(button.up(2, true)).toBe(true);
});
