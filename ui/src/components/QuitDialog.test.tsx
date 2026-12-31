import { fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";

import { TextsProvider } from "../texts";
import { QuitDialog } from "./QuitDialog";

// Plinth is not closed by the second tap of a double one, nor is the question taken away by it.

const [onConfirm, onCancel] = [vi.fn(), vi.fn()];
/** When the question is shown. */
const SHOWN_AT = 1_000;
let now = 0;

beforeEach(() => {
  now = SHOWN_AT;
  vi.spyOn(performance, "now").mockImplementation(() => now);
  onConfirm.mockClear();
  onCancel.mockClear();
  render(
    <TextsProvider language="en">
      <QuitDialog onConfirm={onConfirm} onCancel={onCancel} />
    </TextsProvider>,
  );
});
afterEach(() => vi.restoreAllMocks());

const button = (name: string) => screen.getByRole("button", { name });
const down = (name: string) => fireEvent.pointerDown(button(name), { pointerId: 1, button: 0, pointerType: "mouse" });
const up = (name: string) => fireEvent.pointerUp(button(name), { pointerId: 1, button: 0, pointerType: "mouse" });
/** As Enter and Space do: a click that no pointer made. */
const withKey = (repeat = false) => {
  fireEvent.keyDown(button("Quit"), { key: "Enter", repeat });
  fireEvent.click(button("Quit"), { detail: 0 });
};

test("a yes counts from when it goes down, 300 ms after the question", () => {
  now += 299;
  down("Quit");
  now += 200;
  up("Quit");
  expect(onConfirm).not.toHaveBeenCalled();
  down("Quit");
  up("Quit");
  expect(onConfirm).toHaveBeenCalledTimes(1);
});

test("nor does a key, and one that is held goes on not doing it", async () => {
  withKey();
  now += 400;
  withKey(true);
  expect(onConfirm).not.toHaveBeenCalled();
  fireEvent.keyUp(button("Quit"), { key: "Enter" });
  await new Promise((done) => setTimeout(done, 0));
  withKey();
  expect(onConfirm).toHaveBeenCalledTimes(1);
});

test("a key that was down before the question is no answer to it", () => {
  now += 400;
  withKey(true);
  expect(onConfirm).not.toHaveBeenCalled();
});

test("what presses with neither, as a screen reader, waits too", () => {
  fireEvent.click(button("Quit"), { detail: 0 });
  expect(onConfirm).not.toHaveBeenCalled();
  now += 300;
  fireEvent.click(button("Quit"), { detail: 0 });
  expect(onConfirm).toHaveBeenCalledTimes(1);
});

test("nor do Cancel and a tap outside answer the second tap of a double one", () => {
  const layer = screen.getByRole("alertdialog").parentElement!;
  const outside = () => {
    fireEvent.pointerDown(layer, { pointerId: 1, button: 0, pointerType: "mouse" });
    fireEvent.pointerUp(layer, { pointerId: 1, button: 0, pointerType: "mouse" });
  };
  const cancel = () => {
    down("Cancel");
    up("Cancel");
  };
  for (const answer of [cancel, outside]) answer();
  expect(onCancel).not.toHaveBeenCalled();
  now += 300;
  for (const [at, answer] of [cancel, outside].entries()) {
    answer();
    expect(onCancel).toHaveBeenCalledTimes(at + 1);
  }
});

test("Escape cancels at once", () => {
  fireEvent.keyDown(window, { key: "Escape" });
  expect(onCancel).toHaveBeenCalledTimes(1);
  expect(onConfirm).not.toHaveBeenCalled();
});

/** What a pointer does and when, in ms from the question. */
type Move = [ms: number, what: "down" | "up" | "cancel", id: number, on: Element | Window];

/** Does `moves` in order; between them the browser goes on, as between two fingers. */
async function fingers(pointerType: "touch" | "pen", moves: Move[]) {
  for (const [ms, what, pointerId, on] of moves) {
    now = SHOWN_AT + ms;
    const send = { down: fireEvent.pointerDown, up: fireEvent.pointerUp, cancel: fireEvent.pointerCancel }[what];
    // A finger is looked for where it lifts, and here nothing has a size: at 0 it is on a button, and further, outside.
    const at = on === layer() ? 50 : 0;
    send(on, { pointerId, button: 0, pointerType, clientX: at, clientY: at });
    await new Promise((done) => setTimeout(done, 0));
  }
}
const layer = () => screen.getByRole("alertdialog").parentElement!;
const ANSWERS: [what: string, on: () => Element, answer: typeof onConfirm][] = [
  ["Quit", () => button("Quit"), onConfirm],
  ["Cancel", () => button("Cancel"), onCancel],
  ["a tap outside", layer, onCancel],
];

for (const pointerType of ["touch", "pen"] as const) {
  for (const [what, on, answer] of ANSWERS) {
    test(`${what} with a ${pointerType} that went down too soon is no answer, whatever another finger does`, async () => {
      // Another one, that was down before, lifts meanwhile.
      await fingers(pointerType, [[120, "down", 1, on()], [250, "up", 2, window], [340, "up", 1, on()]]);
      expect(answer).not.toHaveBeenCalled();
      // Or is taken away by the system.
      await fingers(pointerType, [[120, "down", 1, on()], [250, "cancel", 2, window], [340, "up", 1, on()]]);
      expect(answer).not.toHaveBeenCalled();
    });

    test(`${what} with a ${pointerType} that went down too soon is no answer, though another finger goes down in time`, async () => {
      await fingers(pointerType, [[120, "down", 1, on()], [320, "down", 2, window], [360, "up", 1, on()]]);
      expect(answer).not.toHaveBeenCalled();
      // The other one has done nothing on it, and one that goes down now is an answer.
      await fingers(pointerType, [[380, "up", 2, window], [400, "down", 3, on()], [440, "up", 3, on()]]);
      expect(answer).toHaveBeenCalledTimes(1);
    });

    test(`${what} with a ${pointerType} that went down in time is an answer, though another finger was down too soon`, async () => {
      await fingers(pointerType, [[120, "down", 2, window], [320, "down", 1, on()], [360, "up", 1, on()]]);
      expect(answer).toHaveBeenCalledTimes(1);
    });
  }
}

test("a key that went down too soon is no answer, though a finger lifts or goes down meanwhile", async () => {
  now += 100;
  fireEvent.keyDown(button("Quit"), { key: " " });
  await fingers("touch", [[150, "down", 2, window], [200, "up", 2, window], [350, "down", 3, window]]);
  // Space presses as it is let go.
  fireEvent.click(button("Quit"), { detail: 0 });
  fireEvent.keyUp(button("Quit"), { key: " " });
  expect(onConfirm).not.toHaveBeenCalled();
});

test("nor is a finger that went down too soon, though a key is pressed meanwhile", async () => {
  await fingers("touch", [[120, "down", 1, button("Quit")]]);
  now = SHOWN_AT + 320;
  fireEvent.keyDown(window, { key: "Shift" });
  fireEvent.keyUp(window, { key: "Shift" });
  await fingers("touch", [[360, "up", 1, button("Quit")]]);
  expect(onConfirm).not.toHaveBeenCalled();
});

test("a finger that goes down again as soon as it lifts counts from the second time", async () => {
  now += 200;
  down("Quit");
  up("Quit");
  now += 50;
  // The browser has done nothing else between the two.
  down("Quit");
  await new Promise((done) => setTimeout(done, 0));
  now += 100;
  up("Quit");
  expect(onConfirm).not.toHaveBeenCalled();
});

test("a key that went down too soon is no answer, though another one goes down in time", () => {
  now += 100;
  fireEvent.keyDown(button("Quit"), { key: " " });
  now += 220;
  fireEvent.keyDown(button("Quit"), { key: "Shift" });
  now += 40;
  // As the browser does: Space presses as it is let go.
  fireEvent.keyUp(button("Quit"), { key: " " });
  fireEvent.click(button("Quit"), { detail: 0 });
  expect(onConfirm).not.toHaveBeenCalled();
});

test("a key that goes down again as soon as it is let go counts from the second time", async () => {
  now += 100;
  fireEvent.keyDown(button("Quit"), { key: " " });
  fireEvent.keyUp(button("Quit"), { key: " " });
  now += 100;
  fireEvent.keyDown(button("Quit"), { key: " " });
  await new Promise((done) => setTimeout(done, 0));
  now += 200;
  fireEvent.keyUp(button("Quit"), { key: " " });
  fireEvent.click(button("Quit"), { detail: 0 });
  expect(onConfirm).not.toHaveBeenCalled();
});
