import { describe, expect, test } from "vitest";

import type { EditAction, EditButton, EditFace, Look } from "./adapters/panelApi";
import { changedFace, shownFace, stateCalled, statesOf } from "./buttonStates";
import { NO_LOOK } from "./look";
import { CATALOGUES } from "./texts";

const say = { ...CATALOGUES.en.editor, labels: {} };
const key = (one: string): EditAction => ({ kind: "keys", keys: [one] });
const icon = (name: string) => ({ kind: "named", name }) as const;

const face = (value: string, its: Partial<EditFace> = {}): EditFace => ({
  value,
  label: null,
  labelLanguage: null,
  tap: null,
  look: NO_LOOK,
  ...its,
});

const LOOK: Look = {
  icon: icon("lucide:sun"),
  image: { kind: "file", path: "images/day.png" },
  hideLabel: true,
  tone: "info",
  style: { "color.button.border": "#445566", "color.button.shadow": "#000000" },
  sublabel: "Of the hut",
};

const button = (faces: EditFace[], its: Partial<EditButton> = {}): EditButton => ({
  id: "lamp",
  place: { kind: "page", folder: null, page: "main" },
  row: 1,
  col: 2,
  rowSpan: 1,
  colSpan: 1,
  label: "Lamp",
  labelLanguage: "en",
  tap: key("l"),
  longPress: key("n"),
  doubleTap: null,
  faces,
  shows: true,
  look: LOOK,
  copyOf: null,
  keysLanguage: null,
  changesEveryLanguage: false,
  onPanel: { kind: "shown" },
  ...its,
});

/** Its states, each with the place it is changed at; their names as people read them, whatever the capitals. */
const states = (...values: string[]) =>
  statesOf(button(values.map((value) => face(value))), say).map(({ face, name }) => [name.toLowerCase(), face]);

describe("the states there are to choose", () => {
  test("off_is_the_button_when_only_on_is_written", () => {
    expect(states("on")).toEqual([["off", null], ["on", 0]]);
    expect(states("off"), "and on, when only the other is").toEqual([["off", 0], ["on", null]]);
  });

  test("with_both_written_the_button_is_apart", () => {
    // Off goes first, whichever the template writes first.
    expect(states("on", "off")).toEqual([["in both", null], ["off", 1], ["on", 0]]);
    expect(states("off", "on")).toEqual([["in both", null], ["off", 0], ["on", 1]]);
  });

  test("without_a_limit_it_is_normal", () => {
    expect(states("above 80")).toEqual([["normal", null], ["above 80", 0]]);
    // In the order of the template, which is the one that counts.
    expect(states("below 10", "above 80", "above 60")).toEqual([
      ["normal", null],
      ["below 10", 0],
      ["above 80", 1],
      ["above 60", 2],
    ]);
  });

  // The format takes them. The panel shows the first one, and the other is in the file all the same.
  test.each([
    [["on", "on"]],
    [["off", "off"]],
    [["on", "off", "on"]],
    [["above 80", "above 80"]],
    [["above 80", "below 10", "above 80", "above 80"]],
  ])("of %j each one can be chosen, by a name of its own", (values) => {
    const one = button(values.map((value) => face(value)));
    for (const [tag, { editor }] of Object.entries(CATALOGUES)) {
      const said = { ...editor, labels: {} };
      const all = statesOf(one, said);
      const faces = all.flatMap(({ face }) => (face === null ? [] : [face]));
      expect(faces.sort(), tag).toEqual(values.map((_, at) => at));
      const names = all.map(({ name }) => name);
      expect(new Set(names).size, `${tag}: ${names.join(", ")}`).toBe(names.length);
      // What is wrong with one of them is said with that name too.
      for (const { face, name } of all) if (face !== null) expect(stateCalled(one, face, said), tag).toBe(name);
    }
  });

  test("a button that writes none has none to choose", () => {
    expect(states()).toEqual([]);
    expect(statesOf(button([], { shows: false }), say)).toEqual([]);
  });

  test("each of them has another name in every language", () => {
    for (const [tag, { editor }] of Object.entries(CATALOGUES)) {
      for (const values of [["on", "off"], ["above 80", "below 80"]]) {
        const names = statesOf(button(values.map((value) => face(value))), { ...editor, labels: {} }).map(({ name }) => name);
        expect(new Set(names).size, `${tag}: ${names.join(", ")}`).toBe(3);
        expect(names.every((name) => name.trim() !== ""), tag).toBe(true);
      }
    }
  });
});

describe("a button as it is seen in a state", () => {
  test("by itself it is as it is", () => {
    const one = button([face("on", { label: "Lit" })]);
    expect(shownFace(one, null)).toEqual(one);
  });

  test("a state that has nothing is the button", () => {
    const { label, tap, look } = shownFace(button([face("on")]), 0);
    expect({ label, tap, look }).toEqual({ label: "Lamp", tap: key("l"), look: LOOK });
  });

  test("what a state has goes over what the button has, each thing apart", () => {
    const look = { ...NO_LOOK, tone: "danger", style: { "color.button.border": "#ff0000" } };
    const of = (its: Partial<EditFace>) => shownFace(button([face("off"), face("on", its)]), 1);
    expect(of({ label: "Lit", labelLanguage: "es" })).toMatchObject({ label: "Lit", labelLanguage: "es", tap: key("l"), look: LOOK });
    expect(of({ tap: key("x") })).toMatchObject({ label: "Lamp", labelLanguage: "en", tap: key("x") });
    expect(of({ look }).look).toEqual({
      ...LOOK,
      tone: "danger",
      style: { "color.button.border": "#ff0000", "color.button.shadow": "#000000" },
    });
    const pictures = { ...NO_LOOK, icon: icon("lucide:lamp"), image: { kind: "new", id: 7 } as const };
    expect(of({ look: pictures }).look).toEqual({ ...LOOK, icon: icon("lucide:lamp"), image: { kind: "new", id: 7 } });
  });

  test("its other gestures, its place and its size are those of the button", () => {
    const one = button([face("on", { tap: key("x") })]);
    const { id, row, col, longPress, doubleTap } = shownFace(one, 0);
    expect({ id, row, col, longPress, doubleTap }).toEqual({ id: "lamp", row: 1, col: 2, longPress: key("n"), doubleTap: null });
  });
});

describe("a change of a state", () => {
  const two = button([face("on", { label: "Lit" }), face("off", { tap: key("o") })]);

  test("it changes that state and nothing else", () => {
    expect(changedFace(two, 0, { tap: key("x") })).toEqual({ ...two, faces: [face("on", { label: "Lit", tap: key("x") }), two.faces[1]] });
    const look = { ...NO_LOOK, tone: "danger" };
    expect(changedFace(two, 1, { look })).toEqual({ ...two, faces: [two.faces[0], face("off", { tap: key("o"), look })] });
  });

  test("nothing of its own is that of the button again", () => {
    const none = changedFace(changedFace(two, 0, { label: null }), 1, { tap: null });
    expect(none).toEqual({ ...two, faces: [face("on"), face("off")] });
    expect(shownFace(none, 1).tap).toEqual(two.tap);
  });

  test("without a state it changes the button, and what its states have stays", () => {
    const look = { ...LOOK, tone: "warning" };
    expect(changedFace(two, null, { label: "Torch", tap: key("t"), look })).toEqual({ ...two, label: "Torch", tap: key("t"), look });
  });

  test("the draft there was is not touched", () => {
    const before = structuredClone(two);
    changedFace(two, 0, { label: "Burning", look: LOOK });
    changedFace(two, null, { label: "Torch" });
    shownFace(two, 0);
    expect(two).toEqual(before);
  });
});
