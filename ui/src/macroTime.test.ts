import { describe, expect, test } from "vitest";

import type { EditStep } from "./adapters/panelApi";
import { macroMs, MOST } from "./macroTime";
import shared from "./testing/fixtures/macro-times.json" with { type: "json" };

/** Keys in one step, tapped, or held for `holdMs`. */
const keys = (all: string | string[], holdMs: number | null = null): EditStep => ({
  kind: "keys",
  keys: typeof all === "string" ? [all] : all,
  holdMs,
});
const wait = (ms: number): EditStep => ({ kind: "wait", ms });
const go: EditStep = { kind: "app", action: "app.next_page" };
/** An action of the game, whose keys are not known here. */
const game: EditStep = { kind: "other", action: "demo.open_map" };

describe("how long a macro takes at least", () => {
  test.each<[what: string, steps: EditStep[], ms: number]>([
    ["nothing", [], 0],
    ["a tap", [keys("m")], 0],
    ["a tap with a modifier", [keys("shift+m")], 120],
    ["a tap with two modifiers, which go down together", [keys("ctrl+shift+m")], 120],
    ["a modifier alone, which is a key", [keys("shift")], 0],
    ["a key held", [keys("m", 500)], 500],
    ["a key held with a modifier", [keys("shift+m", 800)], 880],
    ["two taps", [keys("m"), keys("c")], 30],
    ["two keys in one step", [keys(["c", "b"])], 30],
    ["several keys in one step, one with a modifier", [keys(["c", "shift+b", "v"])], 180],
    ["a step of two keys after another", [keys("m"), keys(["c", "b"])], 60],
    ["a tap and a key held", [keys("m"), keys("c", 100)], 130],
    ["a wait in place of the gap", [keys("m"), wait(100), keys("c")], 100],
    ["a wait shorter than the gap", [keys("m"), wait(1), keys("c")], 1],
    ["two waits", [keys("m"), wait(100), wait(50), keys("c")], 150],
    ["a wait first", [wait(200), keys("m")], 200],
    ["a wait last", [keys("m"), wait(200)], 200],
    ["going somewhere", [go], 0],
    ["going somewhere between two keys, which keeps the gap", [keys("m"), go, keys("c")], 30],
    ["going somewhere after a wait, which leaves no gap", [keys("m"), wait(200), go, keys("c")], 200],
    ["an action of the game, which is a tap", [keys("m"), game, go, keys("c")], 60],
    ["the example of the format", [keys("shift+m", 800), wait(200), keys(["c", "b"]), go], 1110],
    ["sixteen taps", Array.from({ length: 16 }, () => keys("m")), 450],
  ])("%s", (_, steps, ms) => {
    expect(macroMs(steps)).toBe(ms);
  });
});

test("the most a macro can have", () => {
  expect(MOST).toEqual({ steps: 16, ms: 3000 });
});

/** Written by the tests of Rust: what `Sequence::min_duration` gives for each one. */
type Timed = { steps: EditStep[]; ms: number };
const timed = shared as unknown as Timed[];

const hasModifiers = (chord: string) => chord.includes("+");
const isKeys = (step: EditStep | undefined) => step?.kind === "keys";

/** What there has to be among the cases: without one of these, agreeing says nothing of it. */
const CLASSES: Record<string, (steps: EditStep[]) => boolean> = {
  "a key tapped": (steps) =>
    steps.some((one) => one.kind === "keys" && one.holdMs === null && one.keys.length === 1 && !hasModifiers(one.keys[0])),
  "a key tapped with modifiers": (steps) =>
    steps.some((one) => one.kind === "keys" && one.holdMs === null && one.keys.length === 1 && hasModifiers(one.keys[0])),
  "several keys in a step": (steps) => steps.some((one) => one.kind === "keys" && one.keys.length > 1),
  "a key held": (steps) =>
    steps.some((one) => one.kind === "keys" && one.holdMs !== null && !hasModifiers(one.keys[0])),
  "a key held with modifiers": (steps) =>
    steps.some((one) => one.kind === "keys" && one.holdMs !== null && hasModifiers(one.keys[0])),
  "two steps of keys in a row": (steps) => steps.some((one, at) => isKeys(one) && isKeys(steps[at + 1])),
  "a wait between keys": (steps) =>
    steps.some((one, at) => one.kind === "wait" && isKeys(steps[at - 1]) && isKeys(steps[at + 1])),
  "going somewhere between keys": (steps) =>
    steps.some((one, at) => one.kind === "app" && isKeys(steps[at - 1]) && isKeys(steps[at + 1])),
};

test("it_agrees_with_rust_on_every_case", () => {
  for (const [name, is] of Object.entries(CLASSES)) {
    expect(timed.some(({ steps }) => is(steps)), `there is a case of ${name}`).toBe(true);
  }
  const different = timed.map((one) => ({ ...one, here: macroMs(one.steps) })).filter(({ ms, here }) => ms !== here);
  expect(different).toEqual([]);
});
