import { describe, expect, test } from "vitest";

import type { EditAction, EditButton, EditFace, Look } from "./adapters/panelApi";
import { changedFace, faceOf, isPanelToggle, shownFace, stateCalled, statesOf, withTap } from "./buttonStates";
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

// --- The lock and the mouse button ---

const app = (action: string): EditAction => ({ kind: "app", action });
const TOGGLES = [app("app.toggle_lock"), app("app.toggle_mouse_guard")];
/** One of the two, that writes `faces`; with none, nothing of how it is while it is on. */
const toggle = (tap: EditAction, faces: EditFace[] = [], its: Partial<EditButton> = {}): EditButton =>
  button(faces, { tap, longPress: null, shows: faces.length > 0, ...its });
const named = (one: EditButton) => statesOf(one, say).map(({ face, name }) => [name.toLowerCase(), face]);
const looking = (its: Partial<Look>): Partial<EditFace> => ({ look: { ...NO_LOOK, ...its } });

describe("a button that turns the lock or the mouse guard", () => {
  test("only those two are", () => {
    for (const tap of TOGGLES) expect(isPanelToggle(tap)).toBe(true);
    const others = [null, key("l"), app("app.quit"), app("app.switch_sidebar"), app("app.next_page")];
    for (const other of [...others, { kind: "other", action: "app.toggle_lock" } as const]) expect(isPanelToggle(other)).toBe(false);
  });

  test("the_lock_has_both_though_it_writes_none", () => {
    for (const tap of TOGGLES) {
      expect(named(toggle(tap))).toEqual([["off", null], ["on", 0]]);
      // The one it does not write yet is called as it will be.
      expect(stateCalled(toggle(tap), 0, say)?.toLowerCase()).toBe("on");
      expect(named(toggle(tap, [face("on")])), "and the same once it is written").toEqual([["off", null], ["on", 0]]);
      for (const [tag, { editor }] of Object.entries(CATALOGUES)) {
        const names = statesOf(toggle(tap), { ...editor, labels: {} }).map(({ name }) => name);
        expect(new Set(names).size, `${tag}: ${names.join(", ")}`).toBe(2);
      }
    }
    // Any other that writes none has none to choose.
    for (const tap of [key("l"), app("app.quit"), app("app.next_page"), null]) expect(named(toggle(tap as EditAction))).toEqual([]);
  });

  test("off_written_alone_leaves_on_to_the_button", () => {
    for (const tap of TOGGLES) {
      expect(named(toggle(tap, [face("off")]))).toEqual([["off", 0], ["on", null]]);
      expect(named(toggle(tap, [face("on"), face("off")]))).toEqual([["in both", null], ["off", 1], ["on", 0]]);
      // Those written twice are told apart by their number.
      expect(named(toggle(tap, [face("on"), face("on")]))).toEqual([["off", null], ["on", 0], ["on (2)", 1]]);
      expect(named(toggle(tap, [face("off"), face("off")]))).toEqual([["off", 0], ["off (2)", 1], ["on", null]]);
    }
  });

  test("a state it does not write has nothing of its own, and is seen as the button", () => {
    for (const tap of TOGGLES) {
      const one = toggle(tap);
      expect(faceOf(one, 0)).toEqual(face("on"));
      expect(shownFace(one, 0)).toEqual(one);
      const lit = face("on", { label: "Lit" });
      expect(faceOf(toggle(tap, [face("off"), lit]), 1)).toEqual(lit);
    }
  });

  /** Each thing a state can have, alone. */
  const THINGS: [string, Partial<EditFace>][] = [
    ["a name", { label: "Locked" }],
    ["a name that is empty", { label: "" }],
    ["an icon", looking({ icon: icon("lucide:lock") })],
    ["an image", looking({ image: { kind: "new", id: 7 } })],
    ["a tone", looking({ tone: "warning" })],
    ["a colour", looking({ style: { "color.button.border": "#ffffff" } })],
    ["a second text", looking({ sublabel: "On" })],
  ];

  test.each(THINGS)("%s put in on writes it, and taking_the_last_thing_away_leaves_nothing", (_, its) => {
    for (const tap of TOGGLES) {
      const bare = toggle(tap);
      const put = changedFace(bare, 0, its);
      expect(put).toEqual({ ...bare, shows: true, faces: [face("on", its)] });
      const nothing: Partial<EditFace> = its.look === undefined ? { label: null } : { look: NO_LOOK };
      expect(changedFace(put, 0, nothing), "it is as if it had never been").toEqual(bare);
    }
  });

  test("it stays while it has something", () => {
    const [tap] = TOGGLES;
    const full = toggle(tap, [face("on", { label: "Locked", ...looking({ tone: "warning", icon: icon("lucide:lock") }) })]);
    const nameless = changedFace(full, 0, { label: null });
    expect(nameless).toMatchObject({ shows: true, faces: [{ label: null, look: { tone: "warning" } }] });
    const toneless = changedFace(nameless, 0, looking({ icon: icon("lucide:lock") }));
    expect(toneless.faces).toHaveLength(1);
    // The language of a name that is no longer there is nothing of its own.
    const once = toggle(tap, [face("on", { label: "Locked", labelLanguage: "es" })]);
    expect(changedFace(once, 0, { label: null })).toMatchObject({ shows: false, faces: [] });
    // What changes nothing writes nothing.
    expect(changedFace(toggle(tap), 0, { label: null })).toEqual(toggle(tap));
    expect(changedFace(toggle(tap), 0, { look: NO_LOOK })).toEqual(toggle(tap));
  });

  test("with another beside it, or when it is of off, it is not taken away", () => {
    const [tap] = TOGGLES;
    const own = looking({ tone: "warning" });
    for (const faces of [[face("on", own), face("off")], [face("on", own), face("on")], [face("off", own)]]) {
      const left = changedFace(toggle(tap, faces), 0, { look: NO_LOOK });
      expect(left).toMatchObject({ shows: true });
      expect(left.faces).toEqual([face(faces[0].value), ...faces.slice(1)]);
    }
    // Nor in one that counts its taps: which there are is changed by hand.
    const counts = button([face("on", own)]);
    expect(changedFace(counts, 0, { look: NO_LOOK })).toEqual({ ...counts, faces: [face("on")] });
  });

  test("what is changed of the button leaves how it is while it is on", () => {
    const [tap] = TOGGLES;
    const one = toggle(tap, [face("on", { label: "Locked" })]);
    expect(changedFace(one, null, { label: "Lock it" })).toEqual({ ...one, label: "Lock it" });
    expect(changedFace(toggle(tap), null, { label: "Lock it" })).toEqual({ ...toggle(tap), label: "Lock it" });
  });
});

describe("another tap", () => {
  const own = [face("on", { label: "Locked" })];

  test("another_action_takes_its_on_state_away", () => {
    for (const tap of TOGGLES) {
      for (const other of [key("k"), app("app.quit"), app("app.next_page"), null]) {
        const one = toggle(tap, own);
        expect(withTap(one, other)).toEqual({ ...one, tap: other, shows: false, faces: [] });
        expect(withTap(toggle(tap), other)).toEqual({ ...toggle(tap), tap: other });
        const both = toggle(tap, [...own, face("off")]);
        expect(withTap(both, other)).toMatchObject({ shows: false, faces: [] });
      }
    }
  });

  test("from the lock to the mouse it stays, and in one that shows something else too", () => {
    const [lock, mouse] = TOGGLES;
    expect(withTap(toggle(lock, own), mouse)).toEqual(toggle(mouse, own));
    expect(withTap(toggle(mouse, own), lock)).toEqual(toggle(lock, own));
    expect(withTap(toggle(lock, own), lock)).toEqual(toggle(lock, own));
    const counts = button(own);
    expect(withTap(counts, key("k"))).toEqual({ ...counts, tap: key("k") });
    expect(withTap(counts, lock)).toEqual({ ...counts, tap: lock });
    const reads = button([face("above 80")], { tap: null });
    expect(withTap(reads, key("k"))).toEqual({ ...reads, tap: key("k") });
    expect(withTap(button([]), key("k"))).toEqual(button([], { tap: key("k") }));
  });

  test("the draft there was is not touched", () => {
    const one = toggle(TOGGLES[0], own);
    const before = structuredClone(one);
    withTap(one, key("k"));
    changedFace(one, 0, { label: null });
    changedFace(toggle(TOGGLES[0]), 0, { label: "Locked" });
    expect(one).toEqual(before);
  });
});
