import { describe, expect, test } from "vitest";

import type { EditAction, EditButton, EditStep } from "./adapters/panelApi";
import { type Gesture, type Why, whyNot } from "./editorRules";
import { NO_LOOK } from "./look";

const m: EditStep = { kind: "keys", keys: ["m"], holdMs: null };
const wait: EditStep = { kind: "wait", ms: 100 };
const go: EditStep = { kind: "app", action: "app.next_page" };
const game: EditStep = { kind: "other", action: "demo.open_map" };

const loop = (...steps: EditStep[]): EditAction => ({ kind: "loop", steps, asKeys: false, everyMs: 1500 });
const macro = (...steps: EditStep[]): EditAction => ({ kind: "steps", steps });
const keys: EditAction = { kind: "keys", keys: ["m"] };
const hold: EditAction = { kind: "hold", key: "w" };
const repeat: EditAction = { kind: "repeat", keys: ["z"], everyMs: 120 };

/** A plain button that sends a key, with what `its` says of it. */
const button = (its: Partial<EditButton> = {}): EditButton => ({
  id: "b",
  place: { kind: "page", folder: null, page: "main" },
  row: 0,
  col: 0,
  rowSpan: 1,
  colSpan: 1,
  label: "B",
  labelLanguage: null,
  tap: keys,
  longPress: null,
  doubleTap: null,
  faces: [],
  shows: false,
  look: NO_LOOK,
  copyOf: null,
  keysLanguage: null,
  changesEveryLanguage: false,
  onPanel: { kind: "shown" },
  ...its,
});

describe("a loop that goes somewhere", () => {
  for (const gesture of ["tap", "longPress", "doubleTap"] as const) {
    test.each<[what: string, action: EditAction, why: Why | null]>([
      ["at the end", loop(m, go), "loopGoes"],
      ["at the start", loop(go, m), "loopGoes"],
      ["in the middle", loop(m, go, wait, m), "loopGoes"],
      ["and nothing else", loop(go), "loopGoes"],
      ["with any action of the panel", loop(m, { kind: "app", action: "app.switch_sidebar" }), "loopGoes"],
      ["not at all", loop(m, wait, m), null],
      ["not at all, with an action of the game", loop(m, game), null],
      ["once, which is no loop", macro(m, go), null],
    ])(`${gesture}: %s`, (_, action, why) => {
      expect(whyNot(button(), gesture, action)).toBe(why);
    });
  }

  test("what the gesture did does not count, only what it would do", () => {
    expect(whyNot(button({ tap: macro(m, go) }), "tap", loop(m))).toBeNull();
    expect(whyNot(button({ tap: macro(m, go) }), "longPress", loop(m))).toBeNull();
  });

  test.each<[what: string, of: EditButton, gesture: Gesture, why: Why]>([
    ["tapFirst", button({ tap: null, shows: true }), "longPress", "tapFirst"],
    ["onlyTap", button({ tap: { kind: "app", action: "app.toggle_lock" } }), "doubleTap", "onlyTap"],
    ["showsRuns", button({ shows: true }), "tap", "showsRuns"],
    ["repeatAlone", button({ tap: repeat }), "longPress", "repeatAlone"],
    ["oneRuns, in the tap", button({ longPress: hold }), "tap", "oneRuns"],
    ["oneRuns, in the others", button({ tap: hold }), "doubleTap", "oneRuns"],
  ])("%s is said before", (_, of, gesture, why) => {
    expect(whyNot(of, gesture, loop(m, go))).toBe(why);
  });
});
