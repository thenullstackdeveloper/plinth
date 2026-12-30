import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { afterEach, beforeEach, expect, test, vi } from "vitest";

import type { EditAction, EditButton, Editor, EditStep, EditTemplate } from "../adapters/panelApi";
import editorFixture from "../testing/fixtures/editor.json";
import { changeButton, useEditorStore } from "./editorStore";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn() }));

const invokeMock = vi.mocked(invoke);
const listenMock = vi.mocked(listen);

/** Longer than the draft waits to be checked. */
const CHECKED_MS = 200;

const EDITOR = editorFixture as Editor;
const OTHER: Editor = { ...EDITOR, key: "other.yaml", label: "other", revision: 7, bases: [7] };

const STEPS: EditStep[] = [
  { kind: "keys", keys: ["i"], holdMs: 500 },
  { kind: "wait", ms: 200 },
  { kind: "keys", keys: ["k"], holdMs: null },
];
const MACRO: EditAction = { kind: "steps", steps: STEPS };

/** The template the panel has, as its file is now. */
let onPanel: Editor;

async function backend(cmd: string, args: unknown): Promise<unknown> {
  switch (cmd) {
    case "open_editor":
      return structuredClone(onPanel);
    case "list_templates":
      return {
        active: { key: onPanel.key, label: onPanel.label },
        app: null,
        waiting: null,
        locked: false,
        question: null,
        builtin: [],
        user: [EDITOR, OTHER].map(({ key, label }) => ({ key, label })),
      };
    case "save_edit": {
      const { revision, draft } = structuredClone(args) as { revision: number; draft: EditTemplate };
      onPanel = { ...onPanel, revision: revision + 1, bases: [...onPanel.bases, revision + 1], template: draft };
      return { key: onPanel.key, label: onPanel.label, revision: revision + 1, notShown: null, still: null, pictures: {}, left: null };
    }
    case "check_edit":
    case "editor_unsaved":
      return null;
    default:
      throw new Error(`unexpected command ${cmd}`);
  }
}

const store = () => useEditorStore.getState();

/** What the tap of the button `id` does in the draft. */
function tapOf(id: string): EditAction {
  const tap = store().template?.buttons.find((button) => button.id === id)?.tap;
  if (tap === undefined || tap === null) throw new Error(`${id} has no tap`);
  return tap;
}
function copied(): EditAction {
  const action = store().copied;
  if (action === null) throw new Error("nothing is copied");
  return action;
}

const changeOne = (id: string, its: Partial<EditButton>) =>
  store().change((template) => changeButton(template, id, (button) => ({ ...button, ...its })));
const sends = (...keys: string[]): EditAction => ({ kind: "keys", keys });

beforeEach(async () => {
  vi.useFakeTimers();
  onPanel = structuredClone(EDITOR);
  invokeMock.mockReset();
  invokeMock.mockImplementation(backend);
  listenMock.mockReset();
  listenMock.mockResolvedValue(() => {});
  useEditorStore.setState(useEditorStore.getInitialState(), true);
  await store().open();
  await vi.advanceTimersByTimeAsync(CHECKED_MS);
  invokeMock.mockClear();
});

afterEach(() => {
  vi.clearAllTimers();
  vi.useRealTimers();
});

test("nothing is copied at first, and what is copied last is what there is", () => {
  expect(store().copied).toBeNull();
  store().copy(tapOf("map"));
  expect(store().copied).toEqual(sends("m"));
  store().copy(MACRO);
  expect(store().copied).toEqual(MACRO);
});

test("copying changes nothing of the draft, and asks Rust for nothing", async () => {
  store().copy(tapOf("map"));
  await vi.advanceTimersByTimeAsync(CHECKED_MS);
  expect(store().copied).toEqual(sends("m"));
  expect(store()).toMatchObject({ dirty: false, canUndo: false, canRedo: false });
  expect(store().template).toEqual(EDITOR.template);
  expect(invokeMock).not.toHaveBeenCalled();
});

test("copying leaves what was undone to be redone", () => {
  changeOne("map", { tap: sends("h") });
  store().undo();
  store().copy(tapOf("build"));
  expect(store().canRedo).toBe(true);
  store().redo();
  expect(tapOf("map")).toEqual(sends("h"));
  expect(store().copied).toEqual(sends("b"));
});

test("a_copy_does_not_follow_the_original", () => {
  changeOne("map", { tap: MACRO });
  store().copy(tapOf("map"));

  // The one it came from is changed, by a step.
  changeOne("map", { tap: { kind: "steps", steps: STEPS.slice(0, 1) } });
  expect(store().copied).toEqual(MACRO);

  // The one it was pasted in, too.
  changeOne("build", { tap: copied() });
  changeOne("heal", { longPress: copied() });
  changeOne("build", { tap: sends("j") });
  expect(store().copied).toEqual(MACRO);
  expect(tapOf("map")).toEqual({ kind: "steps", steps: STEPS.slice(0, 1) });
  expect(store().template?.buttons.find(({ id }) => id === "heal")?.longPress).toEqual(MACRO);

  // Nor does copying another thing change what was pasted.
  store().copy(sends("x"));
  expect(store().template?.buttons.find(({ id }) => id === "heal")?.longPress).toEqual(MACRO);
});

test("undoing and redoing leave what was copied", () => {
  changeOne("map", { tap: MACRO });
  store().copy(tapOf("map"));
  store().undo();
  expect(tapOf("map")).toEqual(sends("m"));
  expect(store().copied).toEqual(MACRO);
  store().redo();
  expect(store().copied).toEqual(MACRO);
});

test("what was copied stays when the button it came from is taken away", async () => {
  store().copy(tapOf("map"));
  await store().remove("map");
  expect(store().template?.buttons.some(({ id }) => id === "map")).toBe(false);
  expect(store().copied).toEqual(sends("m"));
});

test("what was copied stays when another template is opened", async () => {
  store().copy(tapOf("map"));
  onPanel = structuredClone(OTHER);
  await store().open();
  expect(store().editor?.key).toBe("other.yaml");
  expect(store().copied).toEqual(sends("m"));
});

test("what was copied stays when the draft is discarded", () => {
  changeOne("map", { tap: MACRO });
  store().copy(tapOf("map"));
  store().discard();
  expect(tapOf("map")).toEqual(sends("m"));
  expect(store().copied).toEqual(MACRO);
});

test("what was copied stays when the draft is saved", async () => {
  changeOne("build", { tap: MACRO });
  store().copy(tapOf("build"));
  await store().save();
  expect(store()).toMatchObject({ dirty: false, editor: { revision: 2 } });
  expect(store().copied).toEqual(MACRO);
});

test("what was copied stays when the file is read again", async () => {
  changeOne("map", { tap: MACRO });
  store().copy(tapOf("map"));
  await store().readAgain();
  expect(tapOf("map")).toEqual(sends("m"));
  expect(store().copied).toEqual(MACRO);
});
