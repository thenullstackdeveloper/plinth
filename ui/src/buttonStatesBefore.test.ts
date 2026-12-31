import { describe, expect, test } from "vitest";

import type { EditAction, EditButton, EditFace } from "./adapters/panelApi";
import { changedFace, withTap } from "./buttonStates";
import { whyNot } from "./editorRules";
import { NO_LOOK } from "./look";

// What a button had in the text the draft is made of decides what can be written of it: Rust only makes the states of
// the lock and of the mouse button, and only takes away those of a button that was one of them.

const app = (action: string): EditAction => ({ kind: "app", action });
const [LOCK, MOUSE, QUIT] = ["app.toggle_lock", "app.toggle_mouse_guard", "app.quit"].map(app);
const KEY: EditAction = { kind: "keys", keys: ["k"] };
const HOLD: EditAction = { kind: "hold", key: "w" };

const face = (value: string, its: Partial<EditFace> = {}): EditFace => ({ value, label: null, labelLanguage: null, tap: null, look: NO_LOOK, ...its });
const TONED = { look: { ...NO_LOOK, tone: "info" } };
const button = (tap: EditAction, faces: EditFace[] = [], shows = faces.length > 0): EditButton => ({
  id: "lamp",
  place: { kind: "sidebar" },
  ...{ row: 0, col: 0, rowSpan: 1, colSpan: 1 },
  label: "Lamp",
  labelLanguage: null,
  tap,
  longPress: null,
  doubleTap: null,
  faces,
  shows,
  look: NO_LOOK,
  copyOf: null,
  keysLanguage: null,
  changesEveryLanguage: false,
  onPanel: { kind: "shown" },
});

describe("a button that counted its taps in the file", () => {
  const COUNTS = button(KEY, [face("on", { label: "Lit" }), face("off")]);

  test("has its states back when it is no longer the lock", () => {
    const lock = changedFace(withTap(COUNTS, LOCK, COUNTS), 0, { label: "Locked" }, COUNTS);
    expect(lock).toMatchObject({ tap: LOCK, shows: true, faces: [{ label: "Locked" }, { value: "off" }] });
    expect(withTap(lock, KEY, COUNTS)).toEqual(COUNTS);
    expect(withTap(withTap(lock, MOUSE, COUNTS), KEY, COUNTS)).toEqual(COUNTS);
  });

  test("keeps the one it has while it is the lock, though nothing is left in it", () => {
    const one = button(KEY, [face("on", { label: "Lit" })]);
    const bare = changedFace(withTap(one, LOCK, one), 0, { label: null }, one);
    expect(bare).toMatchObject({ shows: true, faces: [face("on")] });
  });

  test("cannot be what a button with states cannot, while it is the lock either", () => {
    const lock = withTap(COUNTS, LOCK, COUNTS);
    expect(whyNot(lock, "tap", QUIT, null, COUNTS)).toBe("showsPanel");
    expect(whyNot(lock, "tap", HOLD, null, COUNTS)).toBe("showsRuns");
    for (const action of [KEY, LOCK, MOUSE]) expect(whyNot(lock, "tap", action, null, COUNTS)).toBeNull();
    // One that was the lock already can be anything.
    const was = button(LOCK, [face("on", TONED)]);
    for (const action of [KEY, QUIT, HOLD, MOUSE]) expect(whyNot(was, "tap", action, null, was)).toBeNull();
  });
});

describe("a lock of the file", () => {
  test("has what it had while it is on, when it is made another button and then the lock again", () => {
    for (const was of [button(LOCK, [face("on", TONED), face("off")]), button(LOCK, [face("off", TONED)]), button(LOCK, [], true)]) {
      const other = withTap(was, KEY, was);
      expect(other).toEqual({ ...was, tap: KEY, shows: false, faces: [] });
      expect(withTap(other, LOCK, was)).toEqual(was);
      expect(withTap(other, MOUSE, was)).toEqual({ ...was, tap: MOUSE });
      for (const action of [LOCK, MOUSE, QUIT, HOLD]) expect(whyNot(other, "tap", action, null, was), "nothing is in the way").toBeNull();
    }
  });

  test("keeps a state somebody wrote empty, and one written here goes", () => {
    const byHand = button(LOCK, [face("on")]);
    const put = changedFace(byHand, 0, TONED, byHand);
    expect(changedFace(put, 0, { look: NO_LOOK }, byHand)).toEqual(byHand);
    const plain = button(LOCK);
    expect(changedFace(changedFace(plain, 0, TONED, plain), 0, { look: NO_LOOK }, plain)).toEqual(plain);
    // One that shows itself in no state goes on doing so.
    const shows = button(LOCK, [], true);
    expect(changedFace(changedFace(shows, 0, TONED, shows), 0, { look: NO_LOOK }, shows)).toEqual(shows);
    // With something in it in the file, it goes with the last of it.
    const full = button(LOCK, [face("on", TONED)]);
    expect(changedFace(full, 0, { look: NO_LOOK }, full)).toEqual(plain);
  });

  test("keeps a state that has a name only in other languages, which is not seen here", () => {
    const told = button(LOCK, [face("on", { ...TONED, labelLanguage: "en" })]);
    const left = changedFace(told, 0, { look: NO_LOOK }, told);
    expect(left).toMatchObject({ shows: true, faces: [{ label: null, look: NO_LOOK }] });
  });

  test("without its tap is no button", () => {
    expect(whyNot(button(LOCK, [], true), "tap", null)).toBe("needsTap");
  });
});
