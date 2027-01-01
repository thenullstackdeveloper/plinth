import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { afterEach, beforeEach, expect, test, vi } from "vitest";

import { widgetCardsIn } from "../../e2e/fakeBackend";
import type { EditButton, Editor, EditTemplate } from "../adapters/panelApi";
import editorFixture from "../testing/fixtures/editor.json";
import answered from "../testing/fixtures/editor-widgets.json";
import { toWidget, withWidget } from "../widgets";
import { changeButton, useEditorStore } from "./editorStore";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn() }));

const invokeMock = vi.mocked(invoke);
const listenMock = vi.mocked(listen);

/** Longer than the draft waits to be checked. */
const CHECKED_MS = 200;

const CARDS = widgetCardsIn("en");
/** What Rust opens for a template of three rows and five columns with the CPU as a text, `cpu`, and three widgets. */
const EDITOR = { ...editorFixture, template: answered.opened, widgets: CARDS } as unknown as Editor;

let onPanel: Editor;
let drafts: EditTemplate[];

/** `value` with the fields of everything in it the other way round: Rust sends them in an order of its own. */
const turned = <T>(value: T): T => {
  if (Array.isArray(value)) return value.map(turned) as T;
  if (value === null || typeof value !== "object") return value;
  return Object.fromEntries(Object.entries(value).reverse().map(([key, one]) => [key, turned(one)])) as T;
};

async function backend(cmd: string, args: unknown): Promise<unknown> {
  switch (cmd) {
    case "open_editor":
      return structuredClone(onPanel);
    case "list_templates":
      return { active: { key: onPanel.key, label: onPanel.label }, app: null, waiting: null, locked: false, question: null, builtin: [], user: [] };
    case "save_edit": {
      const { revision, draft } = structuredClone(args) as { revision: number; draft: EditTemplate };
      drafts.push(draft);
      // What is read again has no copies, and says nothing of a widget a button does not have.
      const buttons = draft.buttons.map((button) => {
        const { reads, widget, ...rest } = { ...button, copyOf: null };
        return { ...(reads != null && { reads }), ...(widget != null && { widget: { ...widget, params: turned(widget.params) } }), ...rest };
      });
      onPanel = { ...onPanel, revision: revision + 1, bases: [...onPanel.bases, revision + 1], template: { ...draft, buttons } };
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
const buttonOf = (id: string, template = store().template): EditButton => {
  const button = template?.buttons.find((one) => one.id === id);
  if (button === undefined) throw new Error(`there is no ${id}`);
  return button;
};
const changeOne = (id: string, fn: (button: EditButton) => EditButton) => store().change((template) => changeButton(template, id, fn));
const checked = () => vi.advanceTimersByTimeAsync(CHECKED_MS);

beforeEach(async () => {
  vi.useFakeTimers();
  onPanel = structuredClone(EDITOR);
  drafts = [];
  invokeMock.mockReset();
  invokeMock.mockImplementation(backend);
  listenMock.mockReset();
  listenMock.mockResolvedValue(() => {});
  useEditorStore.setState(useEditorStore.getInitialState(), true);
  await store().open();
  await checked();
});

afterEach(() => {
  vi.clearAllTimers();
  vi.useRealTimers();
});

test("a widget goes in the first gap, measuring the CPU with the first look, and is chosen", () => {
  store().showPane("pages");
  store().addWidget();
  const { chosen, pane, template } = store();
  // The first row has the two cells of `cpu` and that of `memory`.
  expect(buttonOf("button_1")).toMatchObject({
    row: 0,
    col: 3,
    rowSpan: 1,
    colSpan: 1,
    label: "CPU",
    labelLanguage: null,
    tap: null,
    longPress: null,
    doubleTap: null,
    shows: true,
    widget: { name: "performance-meter", look: "radar", params: { measure: "cpu" }, hideValue: false },
  });
  expect({ chosen, pane, many: template?.buttons.length }).toEqual({ chosen: "button_1", pane: "button", many: EDITOR.template.buttons.length + 1 });
  // It lacks nothing: it can be saved as it is, and is undone at once.
  expect(store()).toMatchObject({ dirty: true, problem: null });
  store().undo();
  expect(store()).toMatchObject({ dirty: false, canUndo: false });
  store().redo();
  expect(buttonOf("button_1").widget).toMatchObject({ look: "radar" });
});

test("each one goes in the next gap, until there is none and it says so", () => {
  const free = 15 - 2 - 5;
  for (let n = 1; n <= free; n += 1) store().addWidget();
  const places = store().template?.buttons.slice(-free).map(({ row, col }) => [row, col]);
  expect(places).toEqual([[0, 3], [0, 4], [1, 3], [1, 4], [2, 1], [2, 2], [2, 3], [2, 4]]);
  const { template, chosen } = store();
  store().addWidget();
  expect(store()).toMatchObject({ template, chosen, refused: { why: "noGapForWidget" } });
  // It is not said of what is done next.
  store().undo();
  expect(store().refused).toBeNull();
});

test("without the widgets of Plinth none is added", async () => {
  onPanel = { ...onPanel, widgets: [] };
  useEditorStore.setState(useEditorStore.getInitialState(), true);
  await store().open();
  store().addWidget();
  expect(store()).toMatchObject({ dirty: false, canUndo: false });
});

test("a text becomes a widget in one step, and what it had is back in one", async () => {
  const before = store().template;
  changeOne("cpu", (button) => toWidget(button, CARDS[0]));
  const after = structuredClone(buttonOf("cpu"));
  expect(after).toMatchObject({ label: "CPU", faces: [], widget: { params: { measure: "cpu" } } });
  for (let n = 0; n < 2; n += 1) {
    store().undo();
    expect(store()).toMatchObject({ template: before, dirty: false, canUndo: false });
    store().redo();
    expect(buttonOf("cpu")).toEqual(after);
  }
  await store().save();
  await checked();
  expect(buttonOf("cpu", drafts[0])).toEqual(after);
  // Read again, in another order, it is the same: nothing is left to save. And it is still undone.
  expect(store()).toMatchObject({ dirty: false, canUndo: true });
  store().undo();
  expect(store()).toMatchObject({ dirty: true });
  expect(buttonOf("cpu")).toEqual(buttonOf("cpu", EDITOR.template));
  await store().save();
  await checked();
  expect(drafts[1]).toEqual(before);
});

test("what is saved of a new widget is as it was read again", async () => {
  store().addWidget();
  changeOne("button_1", (button) => withWidget(button, { params: { measure: "memory", unit: "gb" } }));
  await store().save();
  await checked();
  expect(store()).toMatchObject({ dirty: false, error: null });
  expect(Object.keys(buttonOf("button_1").widget?.params ?? {})).toEqual(["unit", "measure"]);
  changeOne("button_1", (button) => withWidget(button, { params: { measure: "memory", unit: "gb" } }));
  expect(store().dirty, "the same again is no change").toBe(false);
});

test("a widget is duplicated, moved, resized and taken away with all that is its own", async () => {
  const { widget, longPress, look } = buttonOf("gauge");
  store().duplicate("gauge");
  expect(buttonOf("button_1")).toMatchObject({ widget, longPress, look, label: "RAM", copyOf: "gauge" });
  changeOne("button_1", (button) => withWidget(button, { look: "bar" }));
  expect(buttonOf("gauge").widget, "the first one stays").toEqual(widget);
  await store().move("gauge", { place: { kind: "page", folder: null, page: "main" }, row: 2, col: 4 });
  expect(buttonOf("gauge")).toMatchObject({ row: 2, col: 4, widget });
  store().resizeButton("radar", { rowSpan: 2, colSpan: 1 });
  expect(buttonOf("radar"), "`map` is under it").toMatchObject({ rowSpan: 1 });
  store().resizeButton("bar", { rowSpan: 2, colSpan: 2 });
  expect(buttonOf("bar")).toMatchObject({ rowSpan: 2, colSpan: 2, widget: EDITOR.template.buttons.find(({ id }) => id === "bar")?.widget });
  await store().remove("gauge");
  expect(store().template?.buttons.some(({ id }) => id === "gauge")).toBe(false);
});

test("what leaves a folder cut off is asked of Rust with the widgets as they are", async () => {
  store().addWidget();
  await checked();
  invokeMock.mockClear();
  await store().move("button_1", { place: { kind: "page", folder: null, page: "main" }, row: 2, col: 3 });
  const asked = invokeMock.mock.calls.filter(([cmd]) => cmd === "check_edit").map(([, args]) => (args as unknown as { draft: EditTemplate }).draft);
  expect(asked.length).toBeGreaterThan(0);
  for (const draft of asked) expect(buttonOf("button_1", draft)).toMatchObject({ tap: null, widget: { look: "radar" } });
});
