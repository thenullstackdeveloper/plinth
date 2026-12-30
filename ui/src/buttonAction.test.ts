import { expect, test } from "vitest";

import type { EditAction, EditStep } from "./adapters/panelApi";
import { macro, macroAs, stateName, stepsOf } from "./buttonAction";
import { CATALOGUES } from "./texts";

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

test("the states of a button are said in the language of the window", () => {
  const said = (tag: "en" | "es" | "ja") =>
    ["on", "off", "above 80", "below 10"].map((value) => stateName(value, { ...CATALOGUES[tag].editor, labels: {} }));
  expect(said("en")).toEqual(["on", "off", "above 80", "below 10"]);
  expect(said("es")).toEqual(["encendido", "apagado", "por encima de 80", "por debajo de 10"]);
  expect(said("ja")).toEqual(["オン", "オフ", "80 より上", "10 より下"]);
});

test("a state that is not known is said as the template writes it", () => {
  const say = { ...CATALOGUES.es.editor, labels: {} };
  expect(stateName("", say)).toBe("");
  expect(stateName("half", say)).toBe("half");
});
