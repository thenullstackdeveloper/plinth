import { invoke } from "@tauri-apps/api/core";
import { beforeEach, expect, test, vi } from "vitest";

import type { Editor, EditTemplate, LooksDto } from "../adapters/panelApi";
import editorFixture from "../testing/fixtures/editor.json";
import { changeButton, useEditorStore } from "./editorStore";

// How the buttons look is asked of Rust each time the draft changes, and what it said last is shown meanwhile.

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn() }));

const invokeMock = vi.mocked(invoke);
const EDITOR = editorFixture as Editor;

type Asked = { key: string | null; revision: number; base: number; draft: EditTemplate; answer: (looks: LooksDto) => void; fail: () => void };

/** What `look_edit` was asked, in order, to be answered when the test says. */
let asked: Asked[];

/** An answer that is told apart by the name of the button `map`. */
const looksOf = ({ draft }: Pick<Asked, "draft">): LooksDto => ({
  panel: { "--said-of": draft.buttons[0].label },
  tones: {},
  buttons: [],
});

const store = () => useEditorStore.getState();
/** Time for what was answered to be taken. */
const settled = () => new Promise((done) => setTimeout(done, 20));
const rename = (label: string) => store().change((template) => changeButton(template, "map", (button) => ({ ...button, label })));
const nthAsked = async (at: number): Promise<Asked> => {
  await vi.waitFor(() => expect(asked.length).toBeGreaterThan(at));
  return asked[at];
};

beforeEach(async () => {
  asked = [];
  invokeMock.mockReset();
  invokeMock.mockImplementation(async (cmd: string, args?: unknown) => {
    switch (cmd) {
      case "open_editor":
        return structuredClone(EDITOR);
      case "list_templates":
        return { active: { key: EDITOR.key, label: EDITOR.label } };
      case "look_edit":
        return new Promise((answer, fail) => {
          asked.push({ ...(structuredClone(args) as Pick<Asked, "key" | "revision" | "base" | "draft">), answer, fail: () => fail("no") });
        });
      default:
        return null;
    }
  });
  useEditorStore.setState(useEditorStore.getInitialState(), true);
  await store().open();
});

test("how the buttons look is asked when the template is opened, and of each change", async () => {
  expect(store().looks, "nothing is said of it yet").toBeNull();
  const first = await nthAsked(0);
  expect(first).toMatchObject({ key: EDITOR.key, revision: EDITOR.revision, base: EDITOR.revision, draft: EDITOR.template });
  first.answer(looksOf(first));
  await vi.waitFor(() => expect(store().looks).toEqual(looksOf(first)));

  rename("Chart");
  const second = await nthAsked(1);
  expect(second.draft).toEqual(store().template);
  expect(store().looks, "what was said last stays meanwhile").toEqual(looksOf(first));
  second.answer(looksOf(second));
  await vi.waitFor(() => expect(store().looks?.panel).toEqual({ "--said-of": "Chart" }));

  store().undo();
  const third = await nthAsked(2);
  expect(third.draft).toEqual(EDITOR.template);
});

test("an answer that comes after a newer one is not shown", async () => {
  rename("Older");
  rename("Newer");
  await vi.waitFor(() => expect(asked.at(-1)?.draft.buttons[0].label).toBe("Newer"));
  const newer = asked.at(-1)!;
  newer.answer(looksOf(newer));
  await vi.waitFor(() => expect(store().looks?.panel).toEqual({ "--said-of": "Newer" }));
  for (const older of asked.slice(0, -1)) older.answer(looksOf(older));
  await settled();
  expect(store().looks?.panel).toEqual({ "--said-of": "Newer" });
});

test("one that fails leaves what was said before", async () => {
  const first = await nthAsked(0);
  first.answer(looksOf(first));
  await vi.waitFor(() => expect(store().looks).not.toBeNull());
  rename("Chart");
  (await nthAsked(1)).fail();
  await settled();
  expect(store().looks).toEqual(looksOf(first));
  expect(store().error, "nor is it an error of the template").toBeNull();
});

// The values the template has over its theme are those of that text, and Rust has them by its number.
test("the text the draft is made of goes with it, also once it was saved and undone", async () => {
  const { revision } = EDITOR;
  const saved = revision + 1;
  const reply = invokeMock.getMockImplementation()!;
  let onDisk = EDITOR;
  invokeMock.mockImplementation(async (cmd: string, args?: unknown) => {
    if (cmd === "open_editor") return structuredClone(onDisk);
    if (cmd !== "save_edit") return reply(cmd, args as Parameters<typeof reply>[1]);
    onDisk = { ...EDITOR, revision: saved, bases: [revision, saved], template: (args as { draft: EditTemplate }).draft };
    return { key: EDITOR.key, label: EDITOR.label, revision: saved, notShown: null, still: null, pictures: {}, left: null };
  });
  rename("Chart");
  await store().save();
  expect(store().editor?.revision).toBe(saved);
  store().undo();
  await vi.waitFor(() => expect(asked.at(-1)).toMatchObject({ revision: saved, base: revision, draft: EDITOR.template }));
  store().redo();
  rename("Atlas");
  await vi.waitFor(() => expect(asked.at(-1)?.draft.buttons[0].label).toBe("Atlas"));
  expect(asked.at(-1)).toMatchObject({ revision: saved, base: store().base });
});
