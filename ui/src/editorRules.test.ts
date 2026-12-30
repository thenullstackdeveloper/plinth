import { describe, expect, test } from "vitest";

import type { EditAction, EditButton } from "./adapters/panelApi";
import { type Gesture, type Why, whyNot } from "./editorRules";
import { NO_LOOK } from "./look";
import shared from "./testing/fixtures/editor-rules.json" with { type: "json" };

const GESTURES: Gesture[] = ["tap", "longPress", "doubleTap"];
const OTHERS = ["longPress", "doubleTap"] as const;

const keys: EditAction = { kind: "keys", keys: ["m"] };
const steps: EditAction = { kind: "steps", steps: [{ kind: "wait", ms: 100 }] };
const hold: EditAction = { kind: "hold", key: "w" };
const repeat: EditAction = { kind: "repeat", keys: ["z"], everyMs: 120 };
const loop: EditAction = { kind: "loop", steps: [{ kind: "keys", keys: ["f"], holdMs: null }], asKeys: true, everyMs: 1500 };
const unknown: EditAction = { kind: "other", action: "demo.open_map" };
const app = (action: string): EditAction => ({ kind: "app", action });

const quit = app("app.quit");
const lock = app("app.toggle_lock");
const mouse = app("app.toggle_mouse_guard");
/** The three that go in the tap of a button with no other gesture. */
const ONLY_IN_THE_TAP = [quit, lock, mouse];
/** The other actions of the panel, which go in any gesture. */
const ANYWHERE = [
  app("app.switch_sidebar"),
  app("app.next_page"),
  app("app.back"),
  app("app.go_to_page:main"),
  app("app.open_folder:raid"),
  app("app.launch:discord"),
];
const RUNNING = [hold, loop, repeat];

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

/** The other gesture of the two that are not the tap. */
const beside = (gesture: (typeof OTHERS)[number]) => (gesture === "longPress" ? "doubleTap" : "longPress");

type Row = [what: string, of: EditButton, gesture: Gesture, action: EditAction | null, why: Why | null];

/** What `action` is called in the name of a test. */
const called = (action: EditAction | null) =>
  action === null ? "nothing" : action.kind === "app" ? action.action : action.kind;

function check(rows: Row[]) {
  test.each(rows)("%s", (_, of, gesture, action, why) => {
    expect(whyNot(of, gesture, action)).toBe(why);
  });
}

describe("a plain button", () => {
  check([
    ...[keys, steps, hold, repeat, loop, unknown, ...ONLY_IN_THE_TAP, ...ANYWHERE].map(
      (action): Row => [`its tap can be ${called(action)}`, button(), "tap", action, null],
    ),
    ...OTHERS.flatMap((gesture) =>
      [keys, steps, hold, loop, unknown, ...ANYWHERE].map(
        (action): Row => [`its ${gesture} can be ${called(action)}`, button(), gesture, action, null],
      ),
    ),
    ["it needs a tap", button(), "tap", null, "needsTap"],
  ]);
});

describe("`long_press` and `double_tap`", () => {
  check(
    OTHERS.flatMap((gesture): Row[] => [
      [`${gesture} needs a tap`, button({ tap: null, shows: true }), gesture, keys, "tapFirst"],
      ...ONLY_IN_THE_TAP.flatMap((action): Row[] => [
        [`${gesture} does not go with a tap of ${called(action)}`, button({ tap: action }), gesture, keys, "onlyTap"],
        [`${gesture} cannot be ${called(action)}`, button(), gesture, action, "inTheTap"],
        [
          `the tap cannot be ${called(action)} with a ${gesture}`,
          button({ [gesture]: keys }),
          "tap",
          action,
          "noGestures",
        ],
      ]),
      ...ANYWHERE.flatMap((action): Row[] => [
        [`${gesture} goes with a tap of ${called(action)}`, button({ tap: action }), gesture, keys, null],
        [`the tap can be ${called(action)} with a ${gesture}`, button({ [gesture]: keys }), "tap", action, null],
      ]),
      [`${gesture} goes with the other one`, button({ [beside(gesture)]: keys }), gesture, keys, null],
      [`the tap is needed with a ${gesture}`, button({ [gesture]: keys }), "tap", null, "needsTap"],
    ]),
  );

  test("they can always be taken away", () => {
    const taps = [null, keys, hold, repeat, ...ONLY_IN_THE_TAP];
    for (const tap of taps) {
      for (const shows of [false, true]) {
        for (const gesture of OTHERS) {
          const of = button({ tap, shows, longPress: hold, doubleTap: loop });
          expect(whyNot(of, gesture, null), `${gesture}, with ${called(tap)}, shows ${shows}`).toBeNull();
        }
      }
    }
  });
});

describe("`hold`, `loop` and `repeat`", () => {
  check([
    // One a button, counting its three gestures.
    ...[hold, loop].flatMap((running) =>
      OTHERS.flatMap((gesture): Row[] => [
        ...[hold, loop].flatMap((action): Row[] => [
          [
            `the ${gesture} cannot be ${called(action)} with a tap of ${called(running)}`,
            button({ tap: running }),
            gesture,
            action,
            "oneRuns",
          ],
          [
            `the tap cannot be ${called(action)} with a ${gesture} of ${called(running)}`,
            button({ [gesture]: running }),
            "tap",
            action,
            "oneRuns",
          ],
          [
            `the ${gesture} cannot be ${called(action)} with a ${beside(gesture)} of ${called(running)}`,
            button({ [beside(gesture)]: running }),
            gesture,
            action,
            "oneRuns",
          ],
        ]),
        [
          `the ${gesture} can send a key with a tap of ${called(running)}`,
          button({ tap: running }),
          gesture,
          keys,
          null,
        ],
        // What it does now is what goes.
        [
          `a ${gesture} of ${called(running)} can be the other`,
          button({ [gesture]: running }),
          gesture,
          running === hold ? loop : hold,
          null,
        ],
      ]),
    ),
    ...RUNNING.flatMap((running) =>
      RUNNING.map(
        (action): Row => [
          `a tap of ${called(running)} can be ${called(action)}`,
          button({ tap: running }),
          "tap",
          action,
          null,
        ],
      ),
    ),
  ]);
});

describe("`repeat`", () => {
  check(
    OTHERS.flatMap((gesture): Row[] => [
      [`it cannot be the ${gesture}`, button(), gesture, repeat, "repeatAlone"],
      [`it cannot be the tap with a ${gesture}`, button({ [gesture]: keys }), "tap", repeat, "repeatAlone"],
      ...[keys, steps, hold, loop, unknown, ...ANYWHERE].map(
        (action): Row => [
          `with it the ${gesture} cannot be ${called(action)}`,
          button({ tap: repeat }),
          gesture,
          action,
          "repeatAlone",
        ],
      ),
    ]),
  );
});

describe("`show`", () => {
  const showing = button({ shows: true });
  check([
    ...[keys, steps, unknown].map(
      (action): Row => [`its tap can be ${called(action)}`, showing, "tap", action, null],
    ),
    ...RUNNING.map((action): Row => [`its tap cannot be ${called(action)}`, showing, "tap", action, "showsRuns"]),
    ...[...ONLY_IN_THE_TAP, ...ANYWHERE].map(
      (action): Row => [`its tap cannot be ${called(action)}`, showing, "tap", action, "showsPanel"],
    ),
    ["it can go without a tap", showing, "tap", null, null],
    ...OTHERS.flatMap((gesture): Row[] => [
      [`it needs its tap with a ${gesture}`, button({ shows: true, [gesture]: keys }), "tap", null, "needsTap"],
      // The rule is only of its tap.
      ...[keys, hold, loop, ...ANYWHERE].map(
        (action): Row => [`its ${gesture} can be ${called(action)}`, showing, gesture, action, null],
      ),
      ...[keys, hold, app("app.next_page")].map(
        (action): Row => [
          `without a tap its ${gesture} cannot be ${called(action)}`,
          button({ shows: true, tap: null }),
          gesture,
          action,
          "tapFirst",
        ],
      ),
    ]),
  ]);
});

describe("the quit button", () => {
  const dressed = button({ look: { ...NO_LOOK, tone: "info" } });
  check([
    ["it has no look of its own", dressed, "tap", quit, "quitLook"],
    // The others can have it.
    ...[lock, mouse, ...ANYWHERE].map(
      (action): Row => [`one with a look can be ${called(action)}`, dressed, "tap", action, null],
    ),
  ]);
});

describe("with several reasons, the first one is said", () => {
  check([
    ["tapFirst before inTheTap", button({ shows: true, tap: null }), "longPress", quit, "tapFirst"],
    ["tapFirst before repeatAlone", button({ shows: true, tap: null }), "doubleTap", repeat, "tapFirst"],
    ["onlyTap before inTheTap", button({ tap: lock }), "longPress", mouse, "onlyTap"],
    ["onlyTap before repeatAlone", button({ tap: quit }), "doubleTap", repeat, "onlyTap"],
    ["inTheTap before repeatAlone", button({ tap: repeat }), "longPress", lock, "inTheTap"],
    ["noGestures before quitLook", button({ look: { ...NO_LOOK, tone: "info" }, longPress: keys }), "tap", quit, "noGestures"],
    ["noGestures before showsPanel", button({ shows: true, doubleTap: keys }), "tap", lock, "noGestures"],
    ["quitLook before showsPanel", button({ shows: true, look: { ...NO_LOOK, tone: "info" } }), "tap", quit, "quitLook"],
    ["showsRuns before repeatAlone", button({ shows: true, longPress: keys }), "tap", repeat, "showsRuns"],
    ["showsRuns before oneRuns", button({ shows: true, longPress: hold }), "tap", loop, "showsRuns"],
    ["repeatAlone before oneRuns, in the tap", button({ longPress: hold }), "tap", repeat, "repeatAlone"],
    ["repeatAlone before oneRuns, in the others", button({ tap: repeat }), "longPress", hold, "repeatAlone"],
  ]);
});

/** Written by the tests of Rust: what the loader of the templates answers to each one. */
type Judged = { button: EditButton; gesture: Gesture; action: EditAction | null; taken: boolean };
const judged = shared as unknown as Judged[];

test("what_the_rules_allow_the_loader_takes", () => {
  for (const gesture of GESTURES) {
    for (const taken of [true, false]) {
      const some = judged.some((row) => row.gesture === gesture && row.taken === taken);
      expect(some, `there is a ${gesture} that is ${taken ? "" : "not "}taken`).toBe(true);
    }
  }
  const different = judged
    .map((row) => ({ ...row, why: whyNot(row.button, row.gesture, row.action) }))
    .filter(({ why, taken }) => (why === null) !== taken);
  expect(different).toEqual([]);
});
