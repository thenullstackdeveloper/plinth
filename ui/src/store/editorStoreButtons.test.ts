import { invoke } from "@tauri-apps/api/core";
import { afterEach, beforeEach, expect, test, vi } from "vitest";

import type { EditButton, EditPlace, EditProblem, Editor, EditTemplate } from "../adapters/panelApi";
import { NO_LOOK } from "../look";
import editorFixture from "../testing/fixtures/editor.json";
import { changeButton, freshId, placeKey, useEditorStore } from "./editorStore";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn(() => Promise.resolve(() => {})) }));

const invokeMock = vi.mocked(invoke);

/** How long after the last change the draft is checked. */
const CHECK_MS = 150;

const EDITOR = editorFixture as Editor;
const MENUS: EditPlace = { kind: "page", folder: null, page: "menus" };
const SIDEBAR: EditPlace = { kind: "sidebar" };

const problem = (reason: string, message: string, button: string | null = null): EditProblem => ({
  reason,
  message,
  original: null,
  button,
  gesture: null,
  step: null,
  place: null,
  folder: null,
});
const NO_WAY_IN = problem("no-way-in", "Nothing would open the folder `Raid`.");
const NO_WAY_OUT = problem("no-way-out", "There would be no way back from the folder `Raid`.");
const EMPTY_PAGE = problem("empty-page", "The page `Combat` would have no buttons.");

/** The template the panel has, as its file is now. */
let onPanel: Editor;
/** What `check_edit` answers to a draft. */
let check: (draft: EditTemplate) => EditProblem | null | Promise<EditProblem | null>;

type SentDraft = { key: string | null; revision: number; draft: EditTemplate };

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
        user: [{ key: onPanel.key, label: onPanel.label }],
      };
    case "check_edit":
      return check((args as SentDraft).draft);
    case "save_edit": {
      const { key, revision, draft } = structuredClone(args) as SentDraft;
      // Read again from its file, a copy is a button like the others.
      const template = { ...draft, buttons: draft.buttons.map((button) => ({ ...button, copyOf: null })) };
      onPanel = { ...onPanel, revision: revision + 1, bases: [...onPanel.bases, revision + 1], template };
      return { key, label: onPanel.label, revision: revision + 1, notShown: null, still: null, pictures: {}, left: null };
    }
    case "editor_unsaved":
      return null;
    default:
      throw new Error(`unexpected command ${cmd}`);
  }
}

const store = () => useEditorStore.getState();
const pass = (ms: number) => vi.advanceTimersByTimeAsync(ms);

/** The drafts sent to be checked, in order. */
const checked = (): SentDraft[] =>
  invokeMock.mock.calls.filter(([cmd]) => cmd === "check_edit").map(([, args]) => structuredClone(args) as SentDraft);

const draft = (): EditTemplate => {
  const { template } = store();
  if (template === null) throw new Error("nothing is open");
  return template;
};
const ids = (template = draft()) => template.buttons.map(({ id }) => id);
const buttonOf = (id: string, template = draft()): EditButton | undefined => template.buttons.find((one) => one.id === id);
const sizeOf = (n: number): number[] => [draft().pages[n].rows, draft().pages[n].cols];

const setLabel = (id: string, label: string) =>
  store().change((template) => changeButton(template, id, (button) => ({ ...button, label })));

/** `template` with a button called `id` in the gap of the first row. */
const having = (template: EditTemplate, ...more: string[]): EditTemplate => ({
  ...template,
  buttons: [...template.buttons, ...more.map((id) => ({ ...template.buttons[0], id, row: 0, col: 2 }))],
});

/** Opens `editor` as the one on the panel, with nothing done to it. */
async function start(editor: Editor): Promise<void> {
  onPanel = structuredClone(editor);
  useEditorStore.setState(useEditorStore.getInitialState(), true);
  await store().open();
  await pass(CHECK_MS);
  invokeMock.mockClear();
}

beforeEach(async () => {
  vi.useFakeTimers();
  check = () => null;
  invokeMock.mockReset();
  invokeMock.mockImplementation(backend);
  await start(EDITOR);
});

afterEach(() => {
  vi.clearAllTimers();
  vi.useRealTimers();
});

test("a_new_button_has_a_free_id", () => {
  const { template } = EDITOR;
  expect(freshId(template, template)).toBe("button_1");
  expect(freshId(template, null)).toBe("button_1");
  expect(freshId(having(template, "button_1", "button_2"), template)).toBe("button_3");
  expect(freshId(having(template, "button_2"), template)).toBe("button_1");
  expect(freshId(having(template, "button_1", "button_3"), template), "the first one free").toBe("button_2");
  // Each of the two has one the other does not.
  expect(freshId(having(template, "button_1"), having(template, "button_2"))).toBe("button_3");
  // What is only alike takes nothing.
  expect(freshId(having(template, "button_10", "my_button_1"), template)).toBe("button_1");
});

test("a new button is empty, in its cell, and the one chosen", () => {
  store().choose("build");
  store().add(MENUS, 1, 1);
  expect(ids()).toEqual([...ids(EDITOR.template), "button_1"]);
  expect(buttonOf("button_1")).toEqual({
    id: "button_1",
    place: MENUS,
    row: 1,
    col: 1,
    rowSpan: 1,
    colSpan: 1,
    label: "",
    labelLanguage: null,
    tap: null,
    longPress: null,
    doubleTap: null,
    faces: [],
    shows: false,
    look: NO_LOOK,
    copyOf: null,
    keysLanguage: null,
    changesEveryLanguage: false,
    onPanel: { kind: "shown" },
  } satisfies EditButton);
  expect(store()).toMatchObject({ chosen: "button_1", page: "/menus", dirty: true, canUndo: true });
  expect(sizeOf(0)).toEqual([2, 3]);

  store().add(SIDEBAR, 1, 0);
  expect(buttonOf("button_2")).toMatchObject({ place: SIDEBAR, row: 1, col: 0 });
  expect(store()).toMatchObject({ chosen: "button_2", page: "/menus" });
});

test("adding a button is one step, which goes back to the one that was chosen", () => {
  store().choose("build");
  store().add(MENUS, 1, 1);
  store().undo();
  expect(store().template).toEqual(EDITOR.template);
  expect(store()).toMatchObject({ chosen: "build", dirty: false, canUndo: false });
  store().redo();
  expect(store()).toMatchObject({ chosen: "button_1", dirty: true });
});

test("a new button without a name is checked as any other change", async () => {
  const noName = problem("no-name", "The button needs a name.", "button_1");
  check = (sent) => (sent.buttons.some(({ label }) => label === "") ? noName : null);
  store().add(MENUS, 1, 1);
  await pass(CHECK_MS);
  expect(store().problem).toEqual(noName);
});

test("a_removed_id_is_not_used_again_before_saving", async () => {
  await start({ ...EDITOR, template: having(EDITOR.template, "button_1") });
  await store().remove("button_1");
  expect(ids()).not.toContain("button_1");
  // The file still has the other one: with its id, it would be that one changed.
  store().add(MENUS, 0, 2);
  expect(store().chosen).toBe("button_2");
  expect(ids()).toContain("button_2");
  expect(ids()).not.toContain("button_1");
});

test("removing a button asks first, and is one step to undo", async () => {
  store().choose("build");
  await store().remove("build");
  const [first] = checked();
  expect(first).toMatchObject({ key: "editor.yaml", revision: 1 });
  const left = ids(EDITOR.template).filter((id) => id !== "build");
  expect(ids(first.draft)).toEqual(left);

  expect(ids()).toEqual(left);
  expect(store()).toMatchObject({ dirty: true, canUndo: true, refused: null });
  const { chosen } = store();
  expect(chosen).not.toBe("build");
  const next = buttonOf(chosen ?? "");
  expect(next && placeKey(next.place), "another one of the page").toBe("/menus");

  store().undo();
  expect(store().template).toEqual(EDITOR.template);
  expect(store()).toMatchObject({ chosen: "build", canUndo: false, dirty: false });
  store().redo();
  expect(ids()).toEqual(left);
});

test("a new button that is removed leaves nothing to save", async () => {
  store().add(MENUS, 1, 1);
  await store().remove("button_1");
  expect(store().template).toEqual(EDITOR.template);
  expect(store().dirty).toBe(false);
});

for (const { id, why } of [
  { id: "open_raid", why: NO_WAY_IN },
  { id: "back", why: NO_WAY_OUT },
  { id: "attack", why: EMPTY_PAGE },
]) {
  test(`a button that cannot go stays, and it is said: ${why.reason}`, async () => {
    check = (sent) => (buttonOf(id, sent) === undefined ? why : null);
    store().choose(id);
    await store().remove(id);
    expect(store().template).toEqual(EDITOR.template);
    expect(store()).toMatchObject({ chosen: id, dirty: false, canUndo: false });
    expect(store().refused).toMatchObject({ message: why.message, original: null });
    // Nothing is wrong with the draft: it is as it was.
    await pass(CHECK_MS);
    expect(store().problem).toBeNull();
  });
}

for (const why of [
  problem("no-unlock", "The panel is locked, and no button would unlock it."),
  problem("template", "Another thing is wrong.", "map"),
  problem("does-not-fit", "It does not fit."),
]) {
  test(`a button goes though the draft cannot be saved: ${why.reason}`, async () => {
    check = () => why;
    await store().remove("lock");
    expect(ids()).not.toContain("lock");
    expect(store().refused).toBeNull();
    await pass(CHECK_MS);
    expect(store().problem).toEqual(why);
  });
}

test("a button that is not finished does not hide why another one cannot go", async () => {
  // As Rust does: a button without a name or an action is said before a folder with no way in.
  check = (sent) => {
    const unfinished = sent.buttons.find(({ label, tap, shows }) => label.trim() === "" || (tap === null && !shows));
    if (unfinished !== undefined) return problem("no-name", "The button needs a name.", unfinished.id);
    return buttonOf("open_raid", sent) === undefined ? NO_WAY_IN : null;
  };
  store().add(MENUS, 1, 1);
  store().add(MENUS, 0, 2);
  setLabel("button_2", "Fishing");
  const before = structuredClone(draft());
  await store().remove("open_raid");
  expect(store().template, "nothing changes, not even those that are not finished").toEqual(before);
  expect(store().refused).toMatchObject({ message: NO_WAY_IN.message });

  // Those that are finished are sent as they are. After it, whether the draft was already so is asked.
  const [sent] = checked().slice(-2).map(({ draft }) => draft);
  const isOld = ({ id }: EditButton) => !id.startsWith("button_");
  expect(sent?.buttons.filter(isOld)).toEqual(EDITOR.template.buttons.filter(({ id }) => id !== "open_raid"));

  // What was put in their place is not kept when one goes either.
  await store().remove("build");
  expect(ids()).not.toContain("build");
  expect(buttonOf("button_1")).toMatchObject({ label: "", tap: null });
  expect(buttonOf("button_2")).toMatchObject({ label: "Fishing", tap: null });
});

test("a button goes though a folder was already cut off by another one", async () => {
  check = (sent) => (buttonOf("open_raid", sent)?.tap?.kind === "app" ? null : NO_WAY_IN);
  useEditorStore.getState().change((before) => changeButton(before, "open_raid", (one) => ({ ...one, tap: { kind: "keys", keys: ["r"] } })));
  await store().remove("build");
  expect(ids()).not.toContain("build");
  expect(store().refused).toBeNull();
  await pass(CHECK_MS);
  expect(store().problem, "it is still wrong, and cannot be saved").toEqual(NO_WAY_IN);
});

test("a macro that cannot be does not hide why another button cannot go", async () => {
  const goes = { kind: "app" as const, action: "app.next_page" };
  // As Rust does: a macro is read before the folders are looked at.
  check = (sent) => {
    const tap = buttonOf("map", sent)?.tap;
    if (tap?.kind === "steps" && tap.steps.at(-1)?.kind === "wait") return problem("template", "It ends in a wait.", "map");
    return buttonOf("open_raid", sent) === undefined ? NO_WAY_IN : null;
  };
  const steps = [{ kind: "keys" as const, keys: ["m"], holdMs: null }, goes, { kind: "wait" as const, ms: 200 }];
  store().change((before) => changeButton(before, "map", (one) => ({ ...one, tap: { kind: "steps", steps } })));
  await store().remove("open_raid");
  expect(ids()).toContain("open_raid");
  expect(store().refused).toMatchObject({ message: NO_WAY_IN.message });
  // Where it goes is asked too: it may be the only way.
  expect(buttonOf("map", checked()[0].draft)?.tap).toEqual({ kind: "steps", steps: [goes] });
  expect(buttonOf("map")?.tap, "the draft keeps it whole").toEqual({ kind: "steps", steps });
});

test("what is changed while a removal is asked about is not lost", async () => {
  let answer: (problem: EditProblem | null) => void = () => {};
  check = () => new Promise((done) => (answer = done));
  const removing = store().remove("build");
  setLabel("map", "Chart");
  await pass(0);
  answer(null);
  await removing;
  expect(buttonOf("map")?.label).toBe("Chart");
});

for (const { name, act } of [
  { name: "the next change", act: () => setLabel("map", "Chart") },
  { name: "another button", act: () => store().choose("map") },
]) {
  test(`${name} takes away why the last thing was not done`, async () => {
    check = (sent) => (buttonOf("attack", sent) === undefined ? EMPTY_PAGE : null);
    store().choose("attack");
    await store().remove("attack");
    expect(store().refused).not.toBeNull();
    act();
    expect(store().refused).toBeNull();
  });
}

test("the_size_stays_when_the_farthest_button_goes", async () => {
  // It is the only one in the last column.
  await store().remove("open_raid");
  expect(ids()).not.toContain("open_raid");
  expect(sizeOf(0)).toEqual([2, 3]);
});

test("the size of a page changes alone, and is one step", () => {
  store().resize(MENUS, 3, 5);
  const [menus, ...others] = EDITOR.template.pages;
  expect(store().template).toEqual({ ...EDITOR.template, pages: [{ ...menus, rows: 3, cols: 5 }, ...others] });
  expect(store()).toMatchObject({ dirty: true, canUndo: true });
  store().undo();
  expect(store().template).toEqual(EDITOR.template);
  expect(store().canUndo).toBe(false);

  // A page of a folder is not the one of the root with its name.
  store().resize({ kind: "page", folder: "raid", page: "marks" }, 2, 2);
  expect([0, 1, 2].map(sizeOf)).toEqual([[2, 3], [1, 1], [2, 2]]);
});

test("the size there is already is no change", () => {
  store().resize(MENUS, 2, 3);
  expect(store()).toMatchObject({ dirty: false, canUndo: false });
});

test("what was saved is undone, unless its names come in another language then", async () => {
  setLabel("map", "Chart");
  await store().save();
  expect(store().canUndo).toBe(true);
  store().undo();
  expect(buttonOf("map")?.label).toBe("Map");

  // Plinth changed of language halfway: opened again, what was done is in the one before.
  setLabel("map", "Plan");
  const answer = invokeMock.getMockImplementation();
  invokeMock.mockImplementation(async (cmd, args) => {
    const given = await answer?.(cmd, args);
    if (cmd !== "open_editor") return given;
    const template = changeButton((given as Editor).template, "build", (one) => ({ ...one, label: "Construir", labelLanguage: "es" }));
    return { ...(given as Editor), template };
  });
  await store().save();
  expect(buttonOf("build")?.label).toBe("Construir");
  expect(store()).toMatchObject({ canUndo: false, canRedo: false, dirty: false });
});

// --- The size of a button, and a copy of it ---

test("a button changes its size in one step, and is chosen", () => {
  store().choose("map");
  store().resizeButton("build", { rowSpan: 2, colSpan: 1 });
  expect(store().template).toEqual(changeButton(EDITOR.template, "build", (one) => ({ ...one, rowSpan: 2 })));
  expect(store()).toMatchObject({ chosen: "build", dirty: true, canUndo: true, refused: null });
  store().undo();
  expect(store().template).toEqual(EDITOR.template);
  expect(store()).toMatchObject({ chosen: "map", dirty: false, canUndo: false });
});

test("a size that cannot be is said, with what is in the way, until something else is done", () => {
  store().choose("lock");
  store().resizeButton("map", { rowSpan: 1, colSpan: 2 });
  expect(store().refused).toEqual({ why: "inTheWay", by: "build" });
  expect(store(), "it is said in its card").toMatchObject({ chosen: "map", dirty: false, canUndo: false });
  store().resizeButton("open_raid", { rowSpan: 2, colSpan: 1 });
  expect(store().refused).toEqual({ why: "pageEnds" });
  store().resizeButton("build", { rowSpan: 2, colSpan: 1 });
  expect(store().refused).toBeNull();
});

test("a copy is one step, is chosen, and goes back to the first", () => {
  store().choose("map");
  store().duplicate("map");
  const map = buttonOf("map", EDITOR.template)!;
  expect(ids()).toHaveLength(EDITOR.template.buttons.length + 1);
  expect(buttonOf("button_1")).toEqual({ ...map, id: "button_1", row: 0, col: 2, copyOf: "map" });
  expect(store()).toMatchObject({ chosen: "button_1", page: "/menus", dirty: true, canUndo: true });
  store().undo();
  expect(store().template).toEqual(EDITOR.template);
  expect(store()).toMatchObject({ chosen: "map", dirty: false, canUndo: false });
  store().redo();
  expect(store()).toMatchObject({ chosen: "button_1", dirty: true });
});

test("a copy that has no gap is said, and nothing changes", () => {
  store().duplicate("attack");
  expect(store().refused).toEqual({ why: "noGap" });
  expect(store()).toMatchObject({ chosen: "attack", page: "/combat", dirty: false, canUndo: false });
  expect(store().template).toEqual(EDITOR.template);
});

test("a_copy_has_an_id_that_is_nowhere", async () => {
  // The file still has the one that is taken away.
  await start({ ...EDITOR, template: having(EDITOR.template, "button_1") });
  await store().remove("button_1");
  store().duplicate("map");
  expect(store().chosen, "of one that is saved").toBe("button_2");
  expect(ids()).not.toContain("button_1");

  // Only the file has it: it was saved, and its adding undone.
  await start(EDITOR);
  store().add(MENUS, 1, 1);
  await store().save();
  store().undo();
  expect(ids()).not.toContain("button_1");
  store().duplicate("map");
  expect(store().chosen, "of one that is only in the file").toBe("button_2");

  // Only what can be undone has it.
  await start(EDITOR);
  store().add(MENUS, 1, 1);
  await store().remove("button_1");
  expect(ids()).toEqual(ids(EDITOR.template));
  store().duplicate("map");
  expect(store().chosen, "of one that can come back").toBe("button_2");
  store().duplicate("map");
  expect(store().chosen).toBe("button_3");
});

test("a copy of a button the text does not have yet is of none", () => {
  store().add(MENUS, 1, 1);
  setLabel("button_1", "Fishing");
  store().duplicate("button_1");
  expect(buttonOf("button_2")).toMatchObject({ label: "Fishing", row: 0, col: 2, copyOf: null });
});

test("a copy is of a button that is in the text its draft is made of, whatever is saved", async () => {
  store().add(MENUS, 1, 1);
  setLabel("button_1", "Fishing");
  await store().save();
  store().undo();
  store().redo();
  // It is saved, but the draft is made of the text there was before.
  expect(ids(store().saved!)).toContain("button_1");
  store().duplicate("button_1");
  expect(buttonOf("button_2")).toMatchObject({ label: "Fishing", copyOf: null });

  // And as it is saved, the text is the last one.
  store().undo();
  store().undo();
  store().discard();
  store().duplicate("button_1");
  expect(buttonOf("button_2")).toMatchObject({ label: "Fishing", copyOf: "button_1" });
});

test("a copy that is in the text already is copied from itself, though it still says what it was of", async () => {
  store().duplicate("map");
  const saving = store().save();
  // A change made meanwhile is not opened over: what is saved is still the draft that was sent.
  setLabel("map", "Atlas");
  await saving;
  store().discard();
  expect(buttonOf("button_1")).toMatchObject({ copyOf: "map" });
  store().duplicate("button_1");
  expect(buttonOf("button_2")).toMatchObject({ label: "Map", copyOf: "button_1" });
});

test("a copy of a copy that was saved, undone and done again comes from the first", async () => {
  store().duplicate("map");
  await store().save();
  store().undo();
  store().redo();
  store().duplicate("button_1");
  expect(buttonOf("button_2")).toMatchObject({ copyOf: "map" });
});

test("a copy that is saved is one like the others", async () => {
  store().duplicate("map");
  await store().save();
  expect(store()).toMatchObject({ chosen: "button_1", dirty: false, canUndo: true });
  store().duplicate("button_1");
  expect(buttonOf("button_2")).toMatchObject({ row: 1, col: 1, copyOf: "button_1" });
});

// --- Pages: the rest is in `editorStorePages.test.ts` ---

const NEW_PAGE: EditPlace = { kind: "page", folder: null, page: "page_1" };
const WORDS = { back: "Back" };

/** What Rust says of the first page of `draft` without buttons, which goes before anything else that is wrong. */
const emptyPage = (draft: EditTemplate): EditProblem | null => {
  const empty = draft.pages.find(({ place }) => !draft.buttons.some((button) => placeKey(button.place) === placeKey(place)));
  return empty === undefined ? null : { ...EMPTY_PAGE, place: empty.place };
};

test("a_new_empty_page_does_not_hide_a_folder_cut_off", async () => {
  check = (sent) => emptyPage(sent) ?? (buttonOf("open_raid", sent) === undefined ? NO_WAY_IN : null);
  store().addPage(null, WORDS);
  store().addPage(null, WORDS);
  await pass(CHECK_MS);
  expect(store().problem, "it cannot be saved so").toMatchObject({ reason: "empty-page", place: NEW_PAGE });
  const before = structuredClone(draft());

  invokeMock.mockClear();
  await store().remove("open_raid");
  expect(store().template).toEqual(before);
  expect(store().refused).toMatchObject({ message: NO_WAY_IN.message });
  // What is asked has something in each of the two, inside of them, and each with an id of its own.
  const [asked] = checked();
  const put = asked.draft.buttons.filter(({ place }) => place.kind === "page" && place.page.startsWith("page_"));
  expect(put.map(({ place, row, col }) => [placeKey(place), row, col])).toEqual([
    ["/page_1", 0, 0],
    ["/page_2", 0, 0],
  ]);
  expect(new Set(ids(asked.draft)).size, "no id twice").toBe(asked.draft.buttons.length);

  // What can go goes, and nothing was put in the draft.
  await store().remove("build");
  expect(ids()).toEqual(ids(EDITOR.template).filter((id) => id !== "build"));
  expect(store().refused).toBeNull();
});

test("a page that was there already and is left empty is still said", async () => {
  check = emptyPage;
  store().addPage(null, WORDS);
  await store().remove("attack");
  expect(ids()).toContain("attack");
  expect(store().refused).toMatchObject({ reason: "empty-page", place: { page: "combat" } });
});

test("a_page_id_is_not_used_again_while_it_can_be_undone", async () => {
  const pages = () => draft().pages.map(({ place }) => placeKey(place));
  store().addPage(null, WORDS);
  expect(pages()).toContain("/page_1");
  await store().removePage(NEW_PAGE);
  expect(pages()).not.toContain("/page_1");
  store().addPage(null, WORDS);
  expect(pages(), "the first one can come back").toContain("/page_2");
  // Nor one the file still has.
  const place: EditPlace = { ...NEW_PAGE, page: "page_1" };
  const [first] = EDITOR.template.pages;
  await start({
    ...EDITOR,
    template: {
      ...EDITOR.template,
      pages: [first, { ...first, place }, ...EDITOR.template.pages.slice(1)],
      buttons: [...EDITOR.template.buttons, { ...EDITOR.template.buttons[0], id: "there", place }],
    },
  });
  await store().removePage(place);
  store().addPage("raid", WORDS);
  expect(pages()).toContain("raid/page_2");
  // Undone, there is none any more.
  store().undo();
  store().undo();
  expect(pages()).toContain("/page_1");
});
