import { describe, expect, test } from "vitest";

import {
  app,
  fakeSetup,
  fakeWindow,
  FOLDERS_TEMPLATE,
  HOLD_TEMPLATE,
  LOCK_RULES_TEMPLATE,
  type FakeOptions,
} from "../../e2e/fakeBackend";
import contract from "./fixtures/view-contract.json";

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

  test("the fixture is not empty and every template has its fake", () => {
    expect(sequences.length).toBeGreaterThanOrEqual(10);
    for (const sequence of sequences) {
      expect(sequence.steps.length, sequence.name).toBeGreaterThanOrEqual(2);
      expect(Object.keys(TEMPLATES), sequence.name).toContain(sequence.template);
    }
  });
});
