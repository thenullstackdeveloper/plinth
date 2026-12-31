import { invoke } from "@tauri-apps/api/core";
import { beforeEach, expect, test, vi } from "vitest";

import type { Editor, EditTemplate, Room as PagesRoom } from "../adapters/panelApi";
import editorFixture from "../testing/fixtures/editor.json";
import { useEditorStore } from "./editorStore";

// How many rows and columns fit is of the theme of the draft: Rust says it with how its buttons look.

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn(() => Promise.resolve(() => {})) }));

const invokeMock = vi.mocked(invoke);
const EDITOR = { ...(editorFixture as Editor), template: { ...(editorFixture as Editor).template, theme: { base: "arte", own: 2 } } };

/** The buttons of the sidebar are as much of the theme as those of the pages. */
type Room = PagesRoom & Pick<Editor, "maxSidebar">;
const WITH_ITS_OWN: Room = { maxRows: 2, maxCols: 7, windowRows: 2, windowCols: 6, maxSidebar: 4 };
const WITHOUT: Room = { maxRows: 4, maxCols: 10, windowRows: 4, windowCols: 9, maxSidebar: 6 };
const roomOf = ({ theme }: EditTemplate): Room => (theme.own > 0 ? WITH_ITS_OWN : WITHOUT);

type Asked = { draft: EditTemplate; answer: () => void };
let asked: Asked[];
let save: () => void;

const store = () => useEditorStore.getState();
const room = () => {
  const { maxRows, maxCols, windowRows, windowCols, maxSidebar } = store().editor!;
  return { maxRows, maxCols, windowRows, windowCols, maxSidebar };
};
const answered = async (n: number) => {
  await vi.waitFor(() => expect(asked.length).toBeGreaterThan(n));
  asked[n].answer();
};

beforeEach(async () => {
  asked = [];
  invokeMock.mockReset();
  invokeMock.mockImplementation((cmd: string, args?: unknown) => {
    switch (cmd) {
      case "open_editor":
        return Promise.resolve({ ...structuredClone(EDITOR), ...WITH_ITS_OWN });
      case "list_templates":
        return Promise.resolve({ active: { key: EDITOR.key, label: EDITOR.label }, user: [] });
      case "look_edit": {
        const { draft } = structuredClone(args) as { draft: EditTemplate };
        return new Promise((resolve) => {
          asked.push({ draft, answer: () => resolve({ panel: {}, tones: {}, buttons: [], room: roomOf(draft) }) });
        });
      }
      case "save_edit":
        return new Promise((resolve) => {
          save = () => resolve({ key: EDITOR.key, label: EDITOR.label, revision: EDITOR.revision + 1, notShown: null, still: null, pictures: {}, left: null });
        });
      default:
        return Promise.resolve(null);
    }
  });
  useEditorStore.setState(useEditorStore.getInitialState(), true);
  await store().open();
});

test("what fits follows the theme of the draft, there and back", async () => {
  expect(room()).toEqual(WITH_ITS_OWN);
  store().dropOwnValues();
  await answered(1);
  await vi.waitFor(() => expect(room()).toEqual(WITHOUT));
  expect(store().looks, "it is no colour").toEqual({ panel: {}, tones: {}, buttons: [] });
  store().undo();
  await answered(2);
  await vi.waitFor(() => expect(room()).toEqual(WITH_ITS_OWN));
});

test("the answer of an older draft does not say what fits", async () => {
  store().dropOwnValues();
  store().undo();
  await answered(2);
  await answered(1);
  await new Promise((done) => setTimeout(done));
  expect(room()).toEqual(WITH_ITS_OWN);
});

test("what fits is not lost when what was being saved is", async () => {
  store().setTheme("neon");
  const saving = store().save();
  store().dropOwnValues();
  await answered(2);
  await vi.waitFor(() => expect(room()).toEqual(WITHOUT));
  save();
  await saving;
  expect(store().editor?.revision).toBe(EDITOR.revision + 1);
  expect(room()).toEqual(WITHOUT);
});
