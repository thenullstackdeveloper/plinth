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
  const dressed = button({ look: { ...NO_LOOK, tone: "info", sublabel: "Of the world", hideLabel: true } });
  check([
    // It had no look of its own, and now it takes the one of any other.
    ...[quit, lock, mouse, ...ANYWHERE].map(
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
    ["noGestures, whatever its look", button({ look: { ...NO_LOOK, tone: "info" }, longPress: keys }), "tap", quit, "noGestures"],
    ["noGestures before showsPanel", button({ shows: true, doubleTap: keys }), "tap", lock, "noGestures"],
    ["showsPanel, whatever its look", button({ shows: true, look: { ...NO_LOOK, tone: "info" } }), "tap", quit, "showsPanel"],
    ["showsRuns before repeatAlone", button({ shows: true, longPress: keys }), "tap", repeat, "showsRuns"],
    ["showsRuns before oneRuns", button({ shows: true, longPress: hold }), "tap", loop, "showsRuns"],
    ["repeatAlone before oneRuns, in the tap", button({ longPress: hold }), "tap", repeat, "repeatAlone"],
    ["repeatAlone before oneRuns, in the others", button({ tap: repeat }), "longPress", hold, "repeatAlone"],
  ]);
});

/** Why a state cannot do something. */
type OfState = "stateKeys" | "stateNoTap" | "stateGesture";
const inState = (of: EditButton, gesture: Gesture, action: EditAction | null): string | null => whyNot(of, gesture, action, 0);
const state = (value: string, tap: EditAction | null = null): EditButton["faces"][number] => ({
  value,
  label: null,
  labelLanguage: null,
  tap,
  look: NO_LOOK,
});
/** Those that show something: with a tap, and only to be seen. */
const TWO_STATES = button({ shows: true, faces: [state("on"), state("off", keys)] });
const ONLY_SHOWS = button({ shows: true, tap: null, faces: [state("above 80")] });
const goes: EditAction = { kind: "steps", steps: [{ kind: "keys", keys: ["m"], holdMs: null }, { kind: "app", action: "app.back" }] };

describe("a state", () => {
  test("a_state_only_sends_keys", () => {
    for (const action of [keys, steps, unknown]) expect(inState(TWO_STATES, "tap", action), called(action)).toBeNull();
    const why: OfState = "stateKeys";
    for (const action of [...RUNNING, ...ONLY_IN_THE_TAP, ...ANYWHERE, goes]) {
      expect(inState(TWO_STATES, "tap", action), called(action)).toBe(why);
    }
    // Nothing of its own is what the button does.
    expect(inState(TWO_STATES, "tap", null)).toBeNull();
    expect(whyNot(TWO_STATES, "tap", null), "the button itself needs one").toBe("needsTap");
  });

  test("a_button_that_only_shows_gives_its_states_no_keys", () => {
    const why: OfState = "stateNoTap";
    for (const action of [keys, steps, hold, quit]) expect(inState(ONLY_SHOWS, "tap", action), called(action)).toBe(why);
    expect(inState(ONLY_SHOWS, "tap", null)).toBeNull();
  });

  test("its other gestures are those of the button", () => {
    const why: OfState = "stateGesture";
    for (const of of [TWO_STATES, ONLY_SHOWS, button({ ...TWO_STATES, longPress: keys })]) {
      for (const gesture of OTHERS) {
        for (const action of [keys, steps, hold, ...ANYWHERE]) expect(inState(of, gesture, action), `${gesture}: ${called(action)}`).toBe(why);
      }
    }
  });

  test("the button itself is judged as before", () => {
    for (const gesture of GESTURES) {
      for (const action of [keys, hold, quit, null]) {
        expect(whyNot(TWO_STATES, gesture, action, null)).toBe(whyNot(TWO_STATES, gesture, action));
      }
    }
    expect(whyNot(TWO_STATES, "tap", hold, null)).toBe("showsRuns");
  });
});

describe("the lock and the mouse button", () => {
  const turns = (tap: EditAction, faces: EditButton["faces"] = []): EditButton => button({ tap, faces, shows: faces.length > 0 });
  const WRITTEN = [[], [state("on")], [state("off")], [state("on"), state("off")]];
  const EVERY = [keys, steps, unknown, ...RUNNING, ...ONLY_IN_THE_TAP, ...ANYWHERE, goes];

  test("on_never_sends_keys", () => {
    for (const tap of [lock, mouse]) {
      for (const faces of WRITTEN) {
        const of = turns(tap, faces);
        for (const action of EVERY) expect(inState(of, "tap", action), called(action)).toBe("alwaysDoes");
        // Nothing of its own is what it does, as in any other.
        expect(inState(of, "tap", null)).toBeNull();
        for (const gesture of OTHERS) expect(inState(of, gesture, keys)).toBe("stateGesture");
      }
    }
  });

  test("what it does can be anything else, whatever it has while it is on", () => {
    for (const tap of [lock, mouse]) {
      for (const faces of WRITTEN) {
        // How it is while it is on goes with it: it does not get in the way.
        for (const action of EVERY) expect(whyNot(turns(tap, faces), "tap", action), called(action)).toBeNull();
        expect(whyNot(turns(tap, faces), "tap", null)).toBe("needsTap");
        for (const gesture of OTHERS) expect(whyNot(turns(tap, faces), gesture, keys)).toBe("onlyTap");
      }
    }
  });

  test("one that counts its taps can be one of them if its states send nothing", () => {
    for (const action of [lock, mouse]) {
      for (const faces of WRITTEN.slice(1)) {
        expect(whyNot(button({ shows: true, faces }), "tap", action)).toBeNull();
        expect(whyNot(button({ shows: true, faces, longPress: keys }), "tap", action)).toBe("noGestures");
      }
      for (const faces of [[state("on", keys)], [state("on"), state("off", keys)], [state("above 80")]]) {
        expect(whyNot(button({ shows: true, faces }), "tap", action)).toBe("showsPanel");
      }
      // Without states, what it shows is something Plinth reads, for all that is known.
      expect(whyNot(button({ shows: true }), "tap", action)).toBe("showsPanel");
    }
    for (const action of [quit, ...ANYWHERE]) expect(whyNot(TWO_STATES, "tap", action)).toBe("showsPanel");
  });
});

/** Written by the tests of Rust: what the loader of the templates answers to each one, of the button or of its state `face`. */
type Judged = { button: EditButton; face: number | null; gesture: Gesture; action: EditAction | null; taken: boolean };
const judged = shared as unknown as Judged[];

test("what_the_rules_allow_the_loader_takes", () => {
  for (const gesture of GESTURES) {
    for (const taken of [true, false]) {
      const some = judged.some((row) => row.gesture === gesture && row.taken === taken);
      expect(some, `there is a ${gesture} that is ${taken ? "" : "not "}taken`).toBe(true);
    }
  }
  for (const taken of [true, false]) {
    expect(judged.some((row) => row.face !== null && row.taken === taken), `there is a state that is ${taken}`).toBe(true);
  }
  const different = judged
    .map((row) => ({ ...row, why: whyNot(row.button, row.gesture, row.action, row.face) }))
    .filter(({ why, taken }) => (why === null) !== taken);
  expect(different).toEqual([]);
});
