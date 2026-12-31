import { fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";

import { TextsProvider } from "../texts";
import { QuitDialog } from "./QuitDialog";

// Plinth is not closed by the second tap of a double one, nor is the question taken away by it.

const [onConfirm, onCancel] = [vi.fn(), vi.fn()];
let now = 0;

beforeEach(() => {
  now = 1_000;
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
