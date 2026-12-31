import { invoke } from "@tauri-apps/api/core";
import { beforeEach, expect, test, vi } from "vitest";

import type { EditButton, Editor, EditTemplate, LooksDto } from "../adapters/panelApi";
import { changedFace } from "../buttonStates";
import { NO_LOOK } from "../look";
import shared from "../testing/fixtures/editor-toggles.json" with { type: "json" };
import editorFixture from "../testing/fixtures/editor.json";
import { changeButton, isLookPending, useEditorStore } from "./editorStore";

// What the store says of the lock and of the mouse button: how they were in the text the draft is made of, and whether
// how they look is still to come.

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn(() => Promise.resolve(() => {})) }));

const OPENED = shared.opened as unknown as EditTemplate;
const NO_LOOKS: LooksDto = { panel: {}, tones: {}, buttons: [] };
let onPanel: Editor;
/** How `look_edit` ends, in order; as it should from then on. */
let ends: (() => Promise<LooksDto>)[];

const store = () => useEditorStore.getState();
const find = (id: string): EditButton => store().template!.buttons.find((button) => button.id === id)!;
const put = (id: string, fn: (button: EditButton) => EditButton) => store().change((template) => changeButton(template, id, fn));
const lookAsked = () => vi.mocked(invoke).mock.calls.filter(([cmd]) => cmd === "look_edit").length;

beforeEach(async () => {
  onPanel = { ...(editorFixture as Editor), template: OPENED, revision: 1, bases: [1], readOnly: null };
  ends = [];
  vi.mocked(invoke).mockReset();
  vi.mocked(invoke).mockImplementation(async (cmd: string, args?: unknown) => {
    if (cmd === "open_editor") return structuredClone(onPanel);
    if (cmd === "list_templates") return { active: { key: onPanel.key, label: onPanel.label } };
    if (cmd === "look_edit") return (ends.shift() ?? (async () => NO_LOOKS))();
    if (cmd !== "save_edit") return null;
    const { draft } = structuredClone(args) as { draft: EditTemplate };
    const revision = onPanel.revision + 1;
    onPanel = { ...onPanel, template: draft, revision, bases: [...onPanel.bases, revision] };
    return { key: onPanel.key, label: onPanel.label, revision, notShown: null, still: false, left: null, pictures: {} };
  });
  useEditorStore.setState(useEditorStore.getInitialState(), true);
  await store().open();
});

test("a button is known as it was in the text the draft is made of, also once it is saved and undone", async () => {
  const before = OPENED.buttons.find(({ id }) => id === "mouse")!;
  put("mouse", (button) => changedFace(button, 0, { look: NO_LOOK }, before));
  expect(find("mouse").faces).toEqual([]);
  expect(store().inText(find("mouse"))).toEqual(before);
  await store().save();
  expect(store().inText(find("mouse")), "saved, it is of the new text").toMatchObject({ shows: false, faces: [] });
  store().undo();
  expect(store().inText(find("mouse")), "and undone, of the one there was").toEqual(before);

  store().duplicate("mouse");
  const copy = store().template!.buttons.find(({ copyOf }) => copyOf === "mouse")!;
  expect(store().inText(copy), "a copy is as the one it is a copy of").toEqual(before);
  store().add({ kind: "page", folder: null, page: "main" }, 1, 2);
  expect(store().inText(find(store().chosen!)), "a new one is in no text").toBeUndefined();
});

test("the empty name of on does not come back once it has gone with it", () => {
  put("lock", (button) => changedFace(button, 0, { label: "" }));
  put("lock", (button) => changedFace(button, 0, { label: null }));
  expect(find("lock").faces).toEqual([]);
  expect(store().lastEmptyName(find("lock"), 0), "a space in the field is no name either").toBeNull();
  put("lock", (button) => changedFace(button, 0, { label: "L" }));
  expect(store().lastEmptyName(find("lock"), 0)).toBeNull();
});

test("how a button looks is pending from its change until it is said", async () => {
  await vi.waitFor(() => expect(store().looksOf).toBe(store().template));
  let answer!: (looks: LooksDto) => void;
  ends = [() => new Promise((resolve) => (answer = resolve))];
  put("lock", (button) => ({ ...button, tap: { kind: "app", action: "app.quit" } }));
  expect(isLookPending(store(), find("lock"))).toBe(true);
  expect(isLookPending(store(), find("map")), "of the others it is known").toBe(false);
  answer(NO_LOOKS);
  await vi.waitFor(() => expect(isLookPending(store(), find("lock"))).toBe(false));
  // Its name says nothing of its colours.
  ends = [() => new Promise(() => {})];
  put("lock", (button) => ({ ...button, label: "Leave" }));
  expect(isLookPending(store(), find("lock"))).toBe(false);
});

test("one that fails is told until a later one is said, and an older one says nothing", async () => {
  await vi.waitFor(() => expect(store().looksOf).not.toBeNull());
  let older!: (looks: LooksDto) => void;
  ends = [() => new Promise((resolve) => (older = resolve)), () => Promise.reject("no")];
  put("lock", (button) => ({ ...button, label: "One" }));
  put("lock", (button) => ({ ...button, label: "Two" }));
  await vi.waitFor(() => expect(store().looksFailed).toBe(true));
  older(NO_LOOKS);
  await new Promise((done) => setTimeout(done, 0));
  expect(store().looksFailed, "it is not the answer to what failed").toBe(true);
  const asked = lookAsked();
  put("lock", (button) => ({ ...button, label: "Three" }));
  await vi.waitFor(() => expect(store().looksFailed).toBe(false));
  expect(lookAsked()).toBe(asked + 1);
});
