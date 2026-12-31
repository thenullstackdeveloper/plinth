import { describe, expect, test } from "vitest";

import {
  app,
  DEFAULT_GRID,
  fakeSetup,
  fakeWindow,
  FOLDERS_TEMPLATE,
  game,
  HOLD_TEMPLATE,
  LOCK_RULES_TEMPLATE,
  TOGGLES_TEMPLATE,
  type FakeOptions,
} from "../../e2e/fakeBackend";
import type { Editor, EditProblem, EditTemplate, LooksDto } from "../adapters/panelApi";
import togglesFixture from "./fixtures/editor-toggles.json";
import contract from "./fixtures/view-contract.json";
import defaultTheme from "./fixtures/themes/default.json";

/**
 * The e2e fake backend against what Rust answers. Every sequence of
 * `view-contract.json`, recorded by `crates/plinth-tauri/tests/view_contract.rs`,
 * is replayed against the fake, which must answer each call the same.
 */

/** The fake's options for each template the file names. */
const TEMPLATES: Record<string, FakeOptions> = {
  demo: {},
  "page-buttons": {
    sidebar: [
      app("lock", "Lock", "toggle_lock", 0),
      app("switch_side", "Switch side", "switch_sidebar", 1),
      app("quit", "Quit", "quit", 2),
      app("prev_page", "Prev", "prev_page", 3),
      app("next_page", "Next", "next_page", 4),
    ],
  },
  folders: FOLDERS_TEMPLATE,
  "lock-rules": LOCK_RULES_TEMPLATE,
  hold: HOLD_TEMPLATE,
  toggles: TOGGLES_TEMPLATE,
};

type CallStep = { call: string; args: Record<string, unknown>; answer: unknown };
type EventStep = { event: "templateChanged" };
type Sequence = { name: string; template: string; steps: (CallStep | EventStep)[] };

const sequences = contract.sequences as Sequence[];

/** The window the fake fills, as the tests call it. */
type FakeWindow = {
  __TAURI_INTERNALS__: { invoke(cmd: string, args: Record<string, unknown>): Promise<unknown> };
  __plinthChangeTemplate(data: unknown): void;
};

describe("the e2e fake backend", () => {
  test.each(sequences.map((sequence) => [sequence.name, sequence] as const))(
    "the fake answers %j as Rust does",
    async (name, sequence) => {
      const options = TEMPLATES[sequence.template];
      const w: Record<string, unknown> = {};
      fakeWindow(fakeSetup(options), w);
      const fake = w as unknown as FakeWindow;
      for (const [i, step] of sequence.steps.entries()) {
        if ("event" in step) {
          fake.__plinthChangeTemplate(fakeSetup(options).data);
          continue;
        }
        const answer = await fake.__TAURI_INTERNALS__.invoke(step.call, step.args);
        expect(JSON.parse(JSON.stringify(answer)), `${name} step ${i}`).toEqual(step.answer);
      }
    },
  );

  /** `count` keys in a row. */
  const inARow = (count: number) => Array.from({ length: count }, (_, col) => game(`k${col}`, `K${col}`, 0, col));
  const LARGE = { keySize: "large", layout: "fixed" } as const;

  // The same counts as the tests of `key_in_use` in crates/plinth-tauri/src/panel.rs.
  test.each<[string, FakeOptions, string, number]>([
    ["nine columns with Large", { pages: [inARow(9)], saved: LARGE }, "small", 64],
    ["eight columns with Large", { pages: [inARow(8)], saved: LARGE }, "medium", 80],
    ["seven columns with Large", { pages: [inARow(7)], saved: LARGE }, "large", 96],
    ["seven columns with Medium", { pages: [inARow(7)], saved: { ...LARGE, keySize: "medium" } }, "medium", 80],
    ["seven columns with Fill screen", { pages: [inARow(7)], saved: { ...LARGE, layout: "fill" } }, "small", 64],
    [
      "nine columns with Large on 1920×480",
      {
        pages: [inARow(9)],
        displays: [{ id: "TOUCH", name: "TOUCH", x: 0, y: 0, width: 1920, height: 480, scale: 1, primary: true }],
        saved: { ...LARGE, monitor: "TOUCH", fullScreen: true },
      },
      "large",
      96,
    ],
    [
      "a folder of nine columns with Large",
      {
        pages: [inARow(7)],
        folders: [{ id: "wide", afterPress: "stay", pages: [inARow(9)], pageIds: ["p0"] }],
        saved: LARGE,
      },
      "small",
      64,
    ],
  ])("the fake uses the key size Rust would: %s", async (_, options, keyInUse, px) => {
    const w: Record<string, unknown> = {};
    fakeWindow(fakeSetup(options), w);
    const { invoke } = (w as unknown as FakeWindow).__TAURI_INTERNALS__;
    const keySize = options.saved?.keySize;
    expect(await invoke("display_settings", {})).toMatchObject({ keySize, keyInUse });
    expect(await invoke("render_state", {})).toMatchObject({ grid: { keySize: px, mode: options.saved?.layout } });
  });

  const TOUCH = { id: "TOUCH", name: "TOUCH", x: 0, y: 0, width: 1920, height: 480, scale: 1, primary: true };
  /** Seven columns with a theme whose keys are `min` pixels at least. */
  const themed = (min: number): FakeOptions => ({
    pages: [inARow(7)],
    theme: { ...defaultTheme.vars, "--plinth-size-button-min": `${min}px` },
  });

  // The same counts as `the_settings_say_which_key_sizes_fit` and `a_theme_with_large_keys_sets_them`
  // in crates/plinth-tauri/src/commands.rs.
  test.each<[string, FakeOptions, string[], boolean]>([
    ["nine columns", { pages: [inARow(9)] }, ["small"], false],
    ["eight columns", { pages: [inARow(8)] }, ["small", "medium"], false],
    ["seven columns", { pages: [inARow(7)] }, ["small", "medium", "large"], false],
    [
      "nine columns on 1920×480",
      { pages: [inARow(9)], displays: [TOUCH], saved: { monitor: "TOUCH", fullScreen: true } },
      ["small", "medium", "large"],
      false,
    ],
    ["a theme of 96px", themed(96), ["small", "medium", "large"], true],
    ["a theme of 95px", themed(95), ["small", "medium", "large"], false],
    ["a theme of 80px", themed(80), ["small", "medium", "large"], false],
  ])("the fake says which key sizes fit as Rust would: %s", async (_, options, keysThatFit, templateSetsKeys) => {
    for (const layout of ["fill", "fixed"] as const) {
      const w: Record<string, unknown> = {};
      fakeWindow(fakeSetup({ ...options, saved: { ...options.saved, layout } }), w);
      const settings = await (w as unknown as FakeWindow).__TAURI_INTERNALS__.invoke("display_settings", {});
      expect(settings, layout).toMatchObject({ layout, keysThatFit, templateSetsKeys });
    }
  });

  test("the default grid is the one of the fake until something changes", async () => {
    const w: Record<string, unknown> = {};
    fakeWindow(fakeSetup(), w);
    expect(await (w as unknown as FakeWindow).__TAURI_INTERNALS__.invoke("render_state", {})).toMatchObject({
      grid: DEFAULT_GRID,
    });
  });

  /** What Rust answers to each draft with a lock or a mouse button the window makes. */
  const toggles = togglesFixture as unknown as { opened: EditTemplate; asked: { name: string; draft: EditTemplate; looks: LooksDto; problem: EditProblem | null }[] };

  test.each(toggles.asked.map((one) => [one.name, one] as const))(
    "the fake says how a lock looks and what is wrong with it as Rust does: %s",
    async (_, { draft, looks, problem }) => {
      // It does not measure what reads badly: it is told.
      const badly = looks.buttons.map(({ button, face, failures }) => ({ id: button, face, failures }));
      const w: Record<string, unknown> = {};
      fakeWindow(fakeSetup({ editor: { template: toggles.opened, badly } }), w);
      const { invoke } = (w as unknown as FakeWindow).__TAURI_INTERNALS__;
      const opened = (await invoke("open_editor", {})) as Editor;
      const { key, revision } = opened;
      const said = JSON.parse(JSON.stringify(await invoke("look_edit", { key, revision, draft }))) as LooksDto;
      for (const [at, one] of looks.buttons.entries()) expect(said.buttons[at], `${one.button}, ${one.face}`).toEqual(one);
      expect(said.buttons).toHaveLength(looks.buttons.length);
      expect(await invoke("check_edit", { key, revision, base: revision, draft })).toEqual(problem);
    },
  );

  test("the fixture is not empty and every template has its fake", () => {
    expect(sequences.length).toBeGreaterThanOrEqual(10);
    for (const sequence of sequences) {
      expect(sequence.steps.length, sequence.name).toBeGreaterThanOrEqual(2);
      expect(Object.keys(TEMPLATES), sequence.name).toContain(sequence.template);
    }
  });
});
