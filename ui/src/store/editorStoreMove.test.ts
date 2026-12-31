import { invoke } from "@tauri-apps/api/core";
import { afterEach, beforeEach, expect, test, vi } from "vitest";

import type { EditPlace, EditProblem, Editor, EditTemplate } from "../adapters/panelApi";
import type { Spot } from "../buttonPlaces";
import editorFixture from "../testing/fixtures/editor.json";
import { changeButton, placeKey, useEditorStore } from "./editorStore";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn() }));

const invokeMock = vi.mocked(invoke);

/** How long after the last change the draft is checked. */
const CHECK_MS = 150;

const EDITOR = editorFixture as Editor;

const MENUS: EditPlace = { kind: "page", folder: null, page: "menus" };
const COMBAT: EditPlace = { kind: "page", folder: null, page: "combat" };
const SIDEBAR: EditPlace = { kind: "sidebar" };
/** The only free cell of the first page. */
const GAP: Spot = { place: MENUS, row: 1, col: 1 };

const problemOf = (reason: string): EditProblem => ({
  reason,
  message: `It is ${reason}.`,
  original: null,
  button: null,
  face: null,
  gesture: null,
  step: null,
  place: null,
  folder: null,
});

/** The template the panel has. */
let onPanel: Editor;
/** What `check_edit` answers. */
let check: () => Promise<EditProblem | null>;

async function backend(cmd: string): Promise<unknown> {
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
        user: [{ key: onPanel.key, label: onPanel.label }],
      };
    case "check_edit":
      return check();
    case "editor_unsaved":
      return null;
    default:
      throw new Error(`unexpected command ${cmd}`);
  }
}

const store = () => useEditorStore.getState();

/** The drafts Rust was asked about, in order. */
const checked = (): { key: string | null; revision: number; draft: EditTemplate }[] =>
  invokeMock.mock.calls
    .filter(([cmd]) => cmd === "check_edit")
    .map(([, args]) => structuredClone(args) as unknown as { key: string | null; revision: number; draft: EditTemplate });

const spotOf = (id: string, template = store().template): Spot | undefined => {
  const button = template?.buttons.find((one) => one.id === id);
  return button && { place: button.place, row: button.row, col: button.col };
};

const setLabel = (id: string, label: string, join: string) =>
  store().change((template) => changeButton(template, id, (button) => ({ ...button, label })), { join });

/** Checks that the draft is the one that was opened, with nothing to undo or to save. */
const expectUntouched = () => {
  expect(store().template).toEqual(onPanel.template);
  expect(store()).toMatchObject({ canUndo: false, dirty: false });
};

const pass = (ms: number) => vi.advanceTimersByTimeAsync(ms);

async function openIt(editor: Editor): Promise<void> {
  onPanel = structuredClone(editor);
  useEditorStore.setState(useEditorStore.getInitialState(), true);
  await store().open();
  await pass(CHECK_MS);
  invokeMock.mockClear();
}

beforeEach(async () => {
  vi.useFakeTimers();
  check = () => Promise.resolve(null);
  invokeMock.mockReset();
  invokeMock.mockImplementation(backend);
  await openIt(EDITOR);
});

afterEach(() => {
  vi.clearAllTimers();
  vi.useRealTimers();
});

test("a button that is moved is the one chosen, and its page the one shown", async () => {
  store().choose("attack");
  expect(store()).toMatchObject({ chosen: "attack", page: "/combat" });
  await store().move("wolf", GAP);
  expect(spotOf("wolf")).toEqual(GAP);
  expect(store()).toMatchObject({ chosen: "wolf", page: "/menus", refused: null, dirty: true, canUndo: true });
});

test("moving a button is one step, undone with what was chosen and shown", async () => {
  store().choose("attack");
  await store().move("map", { place: COMBAT, row: 0, col: 0 });
  const after = structuredClone(store().template);
  expect(spotOf("map")).toEqual({ place: COMBAT, row: 0, col: 0 });
  expect(spotOf("attack")).toEqual({ place: MENUS, row: 0, col: 0 });

  store().undo();
  expectUntouched();
  expect(store()).toMatchObject({ chosen: "attack", page: "/combat", canRedo: true });

  store().redo();
  expect(store().template).toEqual(after);
  expect(store()).toMatchObject({ chosen: "map", page: "/combat" });
});

test("moving ends what is being typed", async () => {
  setLabel("map", "Ma", "name");
  await store().move("map", GAP);
  setLabel("map", "M", "name");

  store().undo();
  expect(spotOf("map")).toEqual(GAP);
  expect(store().template?.buttons.find(({ id }) => id === "map")?.label).toBe("Ma");
  store().undo();
  expect(spotOf("map")).toEqual({ place: MENUS, row: 0, col: 0 });
  store().undo();
  expectUntouched();
});

test("a button of the sidebar is moved without another page being shown", async () => {
  store().showPage("/combat");
  await store().move("lock", { place: SIDEBAR, row: 1, col: 0 });
  expect(spotOf("lock")).toEqual({ place: SIDEBAR, row: 1, col: 0 });
  expect(store()).toMatchObject({ chosen: "lock", page: "/combat" });
});

/** Map takes two columns, and there are two buttons under it: Heal, and Build next to it. */
const WIDE: Editor = {
  ...EDITOR,
  template: {
    ...EDITOR.template,
    buttons: EDITOR.template.buttons.map((button) => {
      if (button.id === "map") return { ...button, colSpan: 2 };
      return button.id === "build" ? { ...button, row: 1, col: 1 } : button;
    }),
  },
};

for (const { why, id, to } of [
  { why: "sidebarApart", id: "lock", to: { place: MENUS, row: 0, col: 2 } },
  { why: "severalUnder", id: "map", to: { place: MENUS, row: 1, col: 0 } },
  { why: "noRoom", id: "map", to: { place: MENUS, row: 0, col: 2 } },
  { why: "noSwap", id: "open_raid", to: { place: MENUS, row: 0, col: 0 } },
] satisfies { why: string; id: string; to: Spot }[]) {
  test(`${why} is why it is not moved, and Rust is not asked`, async () => {
    await openIt(WIDE);
    await store().move(id, to);
    expect(store().refused).toEqual({ why });
    expectUntouched();
    await pass(CHECK_MS);
    expect(checked()).toEqual([]);
  });
}

test("the slots of the sidebar are those of the editor", async () => {
  await openIt({ ...EDITOR, maxSidebar: 2 });
  await store().move("lock", { place: SIDEBAR, row: 2, col: 0 });
  expect(store().refused).toEqual({ why: "noRoom" });
  await store().move("lock", { place: SIDEBAR, row: 1, col: 0 });
  expect(spotOf("lock")).toEqual({ place: SIDEBAR, row: 1, col: 0 });
});

test("why it was not moved goes once one is moved", async () => {
  await store().move("lock", GAP);
  expect(store().refused).toEqual({ why: "sidebarApart" });
  await store().move("map", GAP);
  expect(store().refused).toBeNull();
  expect(spotOf("map")).toEqual(GAP);
});

for (const reason of ["no-way-in", "no-way-out", "empty-page"]) {
  test(`${reason} leaves it where it was, and says why`, async () => {
    check = () => Promise.resolve(problemOf(reason));
    await store().move("open_raid", GAP);
    expect(store().refused).toEqual(problemOf(reason));
    expectUntouched();
    // It was asked about the template with the button in its new place.
    const [{ key, revision, draft }, ...others] = checked();
    expect(others).toEqual([]);
    expect({ key, revision }).toEqual({ key: EDITOR.key, revision: EDITOR.revision });
    expect(spotOf("open_raid", draft)).toEqual(GAP);
  });
}

test("one that goes back from another page is shown in its own", async () => {
  check = () => Promise.resolve(problemOf("no-way-in"));
  store().showPage("raid/marks");
  await store().move("open_raid", { place: { kind: "page", folder: "raid", page: "marks" }, row: 0, col: 1 });
  expect(store()).toMatchObject({ page: placeKey(MENUS), chosen: "open_raid", refused: problemOf("no-way-in") });
  expect(store().template).toEqual(EDITOR.template);
});

test("something else wrong with the draft does not stop it", async () => {
  check = () => Promise.resolve(problemOf("bad-keys"));
  await store().move("map", GAP);
  expect(spotOf("map")).toEqual(GAP);
  expect(store().refused).toBeNull();
});

test("a new button that is not finished does not hide what moving would do", async () => {
  store().add(MENUS, 1, 1);
  const id = store().chosen ?? "";
  await pass(CHECK_MS);
  invokeMock.mockClear();

  await store().move(id, { place: MENUS, row: 0, col: 0 });
  // Rust is asked as if it had its name and its key: it says one problem, and that is not the one asked for.
  const asked = checked()[0].draft.buttons.find((button) => button.id === id);
  expect(asked?.label.trim()).not.toBe("");
  expect(asked?.tap).not.toBeNull();
  // And it goes on without them.
  expect(store().template?.buttons.find((button) => button.id === id)).toMatchObject({ label: "", tap: null, row: 0, col: 0 });
});

test("when Rust cannot be asked it is not moved, and it says why", async () => {
  check = () => Promise.reject({ message: "It broke.", original: null });
  await store().move("map", GAP);
  expect(store().refused).toEqual({ message: "It broke.", original: null });
  expectUntouched();
});

test("a draft that changes while Rust is asked is not lost", async () => {
  let answer: (problem: EditProblem | null) => void = () => {};
  check = () => new Promise((resolve) => (answer = resolve));
  const moving = store().move("map", GAP);
  await pass(0);
  setLabel("heal", "Cure", "name");
  answer(null);
  await moving;
  expect(store().template?.buttons.find(({ id }) => id === "heal")?.label).toBe("Cure");
  expect(spotOf("map")).toEqual({ place: MENUS, row: 0, col: 0 });
});

test("the place it is in is nothing to undo", async () => {
  await store().move("map", { place: MENUS, row: 0, col: 0 });
  expectUntouched();
  expect(store().refused).toBeNull();
});
