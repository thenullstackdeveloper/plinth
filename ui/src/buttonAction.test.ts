import { expect, test } from "vitest";

import type { EditAction, EditStep } from "./adapters/panelApi";
import { macro, macroAs, stepsOf } from "./buttonAction";

const KEYS: EditAction = { kind: "repeat", keys: ["c", "b"], everyMs: 120 };

test("several keys that repeat while the button is touched go on doing it with another key", () => {
  const steps = stepsOf(KEYS);
  expect(steps).toHaveLength(2);
  expect(macro([...steps, { kind: "keys", keys: ["x"], holdMs: null }], "repeat", 120)).toEqual({
    ...KEYS,
    keys: ["c", "b", "x"],
  });
});

test("with a wait or a held key they are a macro, which goes once", () => {
  const others: EditStep[] = [
    { kind: "wait", ms: 200 },
    { kind: "keys", keys: ["x"], holdMs: 300 },
  ];
  for (const step of others) {
    const steps = [step, ...stepsOf(KEYS)];
    expect(macro(steps, "repeat", 120)).toEqual({ kind: "steps", steps });
  }
});

test("another time for keys on a loop leaves them as they are written", () => {
  const loop: EditAction = { kind: "loop", steps: [{ kind: "keys", keys: ["c", "b"], holdMs: null }], asKeys: true, everyMs: 500 };
  expect(macroAs(loop, "loop", 800)).toEqual({ ...loop, everyMs: 800 });
  expect(macroAs(loop, "once", 800)).toEqual({ kind: "steps", steps: stepsOf(loop) });
});
