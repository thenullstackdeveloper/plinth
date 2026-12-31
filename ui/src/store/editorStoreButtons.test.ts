import { invoke } from "@tauri-apps/api/core";
import { afterEach, beforeEach, expect, test, vi } from "vitest";

import type { EditAction, EditButton, EditPlace, EditProblem, Editor, EditTemplate } from "../adapters/panelApi";
import { changedFace } from "../buttonStates";
import { NO_LOOK } from "../look";
import editorFixture from "../testing/fixtures/editor.json";
import { unreachable } from "../pagePlaces";
import { asSeen, changeButton, folderPath, freshId, placeKey, useEditorStore } from "./editorStore";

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
  face: null,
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

test("the page of the button that is chosen after a removal is the one shown", async () => {
  // One of «Menus» is chosen and «Combat» is the page that is open.
  store().choose("build");
  store().showPage("/combat");
  await store().remove("build");
  const chosen = buttonOf(store().chosen ?? "");
  expect(chosen && placeKey(chosen.place)).toBe("/menus");
  expect(store().page).toBe("/menus");
  // What was seen comes back with it.
  store().undo();
  expect(store()).toMatchObject({ chosen: "build", page: "/combat" });

  // With the last one of the sidebar the first button of all is chosen, of another page.
  store().showPage("/combat");
  store().choose("lock");
  expect(ids().filter((id) => buttonOf(id)?.place.kind === "sidebar")).toEqual(["lock"]);
  await store().remove("lock");
  const first = buttonOf(store().chosen ?? "");
  expect(first?.place.kind).toBe("page");
  expect(store().page).toBe(first && placeKey(first.place));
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

/** `EDITOR` with another folder beside `Raid`, called `name`, with its page, its way back and the button that opens it. */
const withVault = (name: string): Editor => {
  const { template } = EDITOR;
  const [raid] = template.folders;
  const its = (id: string) => template.buttons.find((button) => button.id === id)!;
  const inside: EditPlace = { kind: "page", folder: "vault", page: "chest" };
  return {
    ...EDITOR,
    template: {
      ...template,
      folders: [raid, { ...raid, id: "vault", name }],
      pages: [...template.pages, { ...template.pages[2], place: inside, name: "Chest" }],
      buttons: [
        ...template.buttons,
        { ...its("open_raid"), id: "open_vault", row: 0, col: 2, tap: { kind: "app", action: "app.open_folder:vault" } },
        { ...its("wolf"), id: "coin", place: inside },
        { ...its("back"), id: "leave", place: inside },
      ],
    },
  };
};
/** What Rust says of a draft: only the first thing that is wrong, a folder nobody opens before one that is not left. */
const firstCut = (sent: EditTemplate): EditProblem | null => {
  const [lost] = unreachable(sent);
  if (lost !== undefined) return problem("no-way-in", `Nothing would open the folder \`${lost.name}\`.`);
  const leads = ({ tap }: EditButton) => tap?.kind === "app" && ["app.back", "app.home"].includes(tap.action);
  const isLeft = (id: string) => sent.buttons.some((button) => button.place.kind === "page" && button.place.folder === id && leads(button));
  const shut = sent.folders.find(({ id }) => !isLeft(id));
  return shut === undefined ? null : problem("no-way-out", `There would be no way back from the folder \`${shut.name}\`.`);
};
const sendsKey = (id: string) =>
  store().change((template) => changeButton(template, id, (button) => ({ ...button, tap: { kind: "keys", keys: ["r"] } })));

// The draft has a folder cut off already, which could be done, and what Rust says is of that one: the second is refused
// as the first would have been, and not left to be found once the other is mended.
test.each<{ name: string; first: string; second: string; reason: string; folder?: string }>([
  { name: "a way in behind another", first: "open_raid", second: "open_vault", reason: "no-way-in" },
  { name: "a way in of a folder called the same", first: "open_raid", second: "open_vault", reason: "no-way-in", folder: "Raid" },
  { name: "a way back behind another", first: "back", second: "leave", reason: "no-way-out" },
  { name: "a way back behind a way in", first: "open_raid", second: "leave", reason: "no-way-out" },
  { name: "a way in behind a way back", first: "leave", second: "open_raid", reason: "no-way-in" },
])("a_second_cut_is_refused_as_the_first: $name", async ({ first, second, reason, folder = "Vault" }) => {
  check = firstCut;
  await start(withVault(folder));
  sendsKey(first);
  const before = structuredClone(draft());
  expect(firstCut(before), "one is cut off already").not.toBeNull();

  await store().remove(second);

  expect(draft()).toEqual(before);
  expect(store().refused).toMatchObject({ reason });
  const of = second === "open_raid" ? "Raid" : folder;
  expect((store().refused as EditProblem).message).toContain(`\`${of}\``);
  // Mended, it is the only one, and it is refused the same.
  store().undo();
  await store().remove(second);
  expect(store().refused).toMatchObject({ reason });
});

test("with a folder cut off, what cuts off no other goes, and so does what mends it", async () => {
  check = firstCut;
  await start(withVault("Vault"));
  sendsKey("open_raid");
  for (const id of ["build", "open_raid", "coin"]) {
    await store().remove(id);
    expect(ids(), id).not.toContain(id);
    expect(store().refused, id).toBeNull();
  }
  await store().removeFolder("raid");
  expect(draft().folders.map(({ id }) => id)).toEqual(["vault"]);
  expect(store().refused).toBeNull();
  // And the one that is left is the first one by now.
  await store().remove("open_vault");
  expect(store().refused).toMatchObject({ reason: "no-way-in" });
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

// --- Folders: what is sent to Rust of each is in `editorStorePages.test.ts` ---

const goTo = (page: string) => ({ kind: "app" as const, action: `app.go_to_page:${page}` });
const open = (folder: string) => ({ kind: "app" as const, action: `app.open_folder:${folder}` });
const folderOf = (id: string) => draft().folders.find((one) => one.id === id);
const at = (page: string, folder: string | null = null): EditPlace => ({ kind: "page", folder, page });

/** What Rust says of the first folder without a name that is new or had it, which goes before what is wrong with a button. */
const unnamed = (sent: EditTemplate, saved = EDITOR.template): EditProblem | null => {
  const one = sent.folders.find(({ id, name }) => name === null && saved.folders.find((old) => old.id === id)?.name !== null);
  return one === undefined ? null : { ...problem("no-folder-name", "The folder needs a name."), folder: one.id };
};

test("a_new_folder_has_a_way_in_and_out", () => {
  store().choose("build");
  store().addFolder({ back: "Atrás" });
  expect(folderOf("folder_1")).toEqual({ id: "folder_1", name: null, nameLanguage: null, afterPress: "close", parent: null });
  const inside = at("page_1", "folder_1");
  expect(draft().pages.at(-1)).toEqual({ place: inside, name: null, nameLanguage: null, background: null, rows: 2, cols: 3, minRows: 0, minCols: 0 });
  const made = draft().buttons.filter(({ id }) => buttonOf(id, EDITOR.template) === undefined);
  expect(made).toHaveLength(2);
  expect(made.find(({ place }) => placeKey(place) === "folder_1/page_1")).toMatchObject({
    label: "Atrás",
    tap: { kind: "app", action: "app.back" },
    row: 0,
    col: 0,
  });
  // In the first gap of the page in sight, row by row.
  expect(made.find(({ place }) => placeKey(place) === "/menus")).toMatchObject({ label: "", tap: open("folder_1"), row: 0, col: 2 });
  expect(store()).toMatchObject({ pane: "pages", page: "folder_1/page_1", refused: null });

  // It is all one step.
  store().undo();
  expect(draft()).toEqual(EDITOR.template);
  expect(store()).toMatchObject({ canUndo: false, dirty: false, chosen: "build", page: "/menus" });
  store().redo();
  expect(folderOf("folder_1")).toBeDefined();

  // Inside another one, from the page that is in sight; and no id is used twice.
  store().addFolder({ back: "Atrás" });
  expect(folderOf("folder_2")).toMatchObject({ parent: "folder_1" });
  expect(buttonsAt("folder_1/page_1").map(({ tap }) => tap)).toContainEqual(open("folder_2"));
  expect(new Set(ids()).size).toBe(ids().length);
  const pages = draft().pages.map(({ place }) => (place.kind === "page" ? place.page : ""));
  expect(new Set(pages).size, "no page is called as another").toBe(pages.length);
  expect(EDITOR.template.folders.every((was) => folderOf(was.id) !== undefined)).toBe(true);
});

/** The buttons of the page `key` of the draft. */
const buttonsAt = (key: string) => draft().buttons.filter(({ place }) => placeKey(place) === key);

test("without_a_free_cell_nothing_is_added", () => {
  // One cell, and a button in it.
  store().showPage("/combat");
  store().addFolder(WORDS);
  expect(draft()).toEqual(EDITOR.template);
  expect(store()).toMatchObject({ refused: { why: "noRoomForFolder" }, canUndo: false, dirty: false, page: "/combat" });
  // A large button takes all of its cells.
  store().showPage("/menus");
  store().change((template) => changeButton(template, "build", (button) => ({ ...button, colSpan: 2 })));
  expect(store().refused, "until something else is done").toBeNull();
  store().change((template) => changeButton(template, "heal", (button) => ({ ...button, colSpan: 2 })));
  store().addFolder(WORDS);
  expect(store().refused).toEqual({ why: "noRoomForFolder" });
  expect(draft().folders).toHaveLength(1);
  // With one more it fits, and it is the last cell of all.
  store().change((template) => changeButton(template, "heal", (button) => ({ ...button, colSpan: 1 })));
  store().addFolder(WORDS);
  expect(store().refused).toBeNull();
  expect(buttonsAt("/menus").at(-1)).toMatchObject({ row: 1, col: 1, tap: open("folder_1") });
});

test("its_button_is_renamed_only_if_they_matched", async () => {
  const [any] = EDITOR.template.buttons;
  const more = [
    { id: "same", label: "Raid", tap: open("raid") },
    { id: "other", label: "To the raid", tap: open("raid") },
    { id: "close", label: "raid", tap: open("raid") },
    { id: "held", label: "Raid", longPress: open("raid") },
    { id: "elsewhere", label: "Raid", tap: open("camp") },
    { id: "plain", label: "Raid" },
  ].map((its, col) => ({ ...any, row: 2, col, ...its }));
  const camp = { ...EDITOR.template.folders[0], id: "camp" };
  await start({ ...EDITOR, template: { ...EDITOR.template, folders: [...EDITOR.template.folders, camp], buttons: [...EDITOR.template.buttons, ...more] } });
  for (const name of ["B", "Bo", "Bosses"]) store().renameFolder("raid", name);
  const labels = () => Object.fromEntries(["open_raid", ...more.map(({ id }) => id)].map((id) => [id, buttonOf(id)?.label]));
  expect(folderOf("raid")?.name).toBe("Bosses");
  expect(folderOf("camp")?.name).toBe("Raid");
  expect(labels()).toEqual({ open_raid: "Bosses", same: "Bosses", other: "To the raid", close: "raid", held: "Raid", elsewhere: "Raid", plain: "Raid" });
  // The letters are undone at once, and both with them.
  store().undo();
  expect(folderOf("raid")?.name).toBe("Raid");
  expect(labels()).toMatchObject({ open_raid: "Raid", same: "Raid" });
  expect(store()).toMatchObject({ canUndo: false, dirty: false });

  // One that was called another thing goes on so, once and for all.
  store().change((template) => changeButton(template, "open_raid", (button) => ({ ...button, label: "Fights" })));
  store().renameFolder("raid", "Bosses");
  expect(labels()).toMatchObject({ open_raid: "Fights", same: "Bosses" });
});

test("a new folder and its button are given their name at once, and only it is taken away with nothing", () => {
  store().addFolder(WORDS);
  const opens = () => draft().buttons.find(({ tap }) => tap?.kind === "app" && tap.action === "app.open_folder:folder_1");
  for (const name of ["S", "Sp", "Spells"]) store().renameFolder("folder_1", name);
  expect([folderOf("folder_1")?.name, opens()?.label]).toEqual(["Spells", "Spells"]);
  // Nothing written is no name.
  for (const name of ["", "  "]) {
    store().renameFolder("folder_1", name);
    expect(folderOf("folder_1")?.name).toBeNull();
  }
  store().renameFolder("folder_1", "Magic");
  expect([folderOf("folder_1")?.name, opens()?.label]).toEqual(["Magic", "Magic"]);
  // One of the file that had none keeps the name of its button.
  store().change((template) => ({ ...template, folders: template.folders.map((one) => (one.id === "raid" ? { ...one, name: null } : one)) }));
  store().renameFolder("raid", "Bosses");
  expect(buttonOf("open_raid")?.label).toBe("Raid");
});

test("what a folder does after a key is a step, and choosing the same is none", () => {
  store().setAfterPress("raid", "close");
  expect(store()).toMatchObject({ canUndo: false, dirty: false });
  store().setAfterPress("raid", "home");
  store().setAfterPress("raid", "stay");
  expect(folderOf("raid")?.afterPress).toBe("stay");
  store().undo();
  expect(folderOf("raid")?.afterPress, "each one apart").toBe("home");
  store().undo();
  expect(draft()).toEqual(EDITOR.template);
});

test("a_folder_without_a_name_does_not_hide_another_cut_off", async () => {
  check = (sent) => emptyPage(sent) ?? unnamed(sent) ?? (buttonOf("open_raid", sent) === undefined ? NO_WAY_IN : null);
  store().addFolder(WORDS);
  store().renameFolder("raid", "");
  await pass(CHECK_MS);
  expect(store().problem, "it cannot be saved so").toMatchObject({ reason: "no-folder-name", folder: "raid" });
  const before = structuredClone(draft());
  invokeMock.mockClear();
  await store().remove("open_raid");
  expect(draft()).toEqual(before);
  expect(store().refused).toMatchObject({ message: NO_WAY_IN.message });
  // Only to ask: what is new has something for a name, and nothing is put in the draft.
  expect(checked()[0].draft.folders.every(({ name }) => name !== null && name.trim() !== "")).toBe(true);
  await store().remove("build");
  expect(folderOf("folder_1")?.name).toBeNull();
  expect(ids()).not.toContain("build");
});

test("a folder goes once Rust says it can, and why it cannot is said", async () => {
  check = (sent) => (sent.folders.length === 0 ? { ...EMPTY_PAGE, place: at("combat") } : null);
  await store().removeFolder("raid");
  expect(draft()).toEqual(EDITOR.template);
  expect(store()).toMatchObject({ refused: { reason: "empty-page" }, canUndo: false });
  // One that is not there asks nothing.
  invokeMock.mockClear();
  await store().removeFolder("nowhere");
  expect(checked()).toEqual([]);
  expect(draft()).toEqual(EDITOR.template);
});

// --- A page that is not saved yet and is left empty by what goes ---

test("a new page whose only button goes with another page is said, and stays", async () => {
  check = emptyPage;
  store().addPage(null, WORDS);
  store().add(NEW_PAGE, 0, 0);
  store().change((template) => changeButton(template, "button_1", (button) => ({ ...button, label: "Fight", tap: goTo("combat") })));
  const before = structuredClone(draft());
  await store().removePage(at("combat"));
  expect(draft()).toEqual(before);
  expect(store().refused).toMatchObject({ reason: "empty-page", place: NEW_PAGE });
  // So does its only button, alone or taken to another page.
  await store().remove("button_1");
  expect(draft()).toEqual(before);
  await store().move("button_1", { place: MENUS, row: 0, col: 2 });
  expect(draft()).toEqual(before);
  // One that was empty before is of no change: what else goes, goes.
  store().addPage(null, WORDS);
  await store().removePage(at("page_2"));
  await store().remove("build");
  expect(ids()).not.toContain("build");
  store().addPage(null, WORDS);
  await store().remove("map");
  expect(ids(), "with one that is empty").not.toContain("map");
});

test("a page that is back, being undone, is said as one that never went", async () => {
  // Its only button leads to the menus.
  const buttons = EDITOR.template.buttons.map((one) => (one.id === "attack" ? { ...one, tap: goTo("menus") } : one));
  await start({ ...EDITOR, template: { ...EDITOR.template, buttons } });
  check = emptyPage;
  await store().removePage(at("combat"));
  await store().save();
  expect(store().saved?.pages).toHaveLength(2);
  store().undo();
  const before = structuredClone(draft());
  for (const act of [() => store().remove("attack"), () => store().removePage(MENUS)]) {
    await act();
    expect(draft()).toEqual(before);
    expect(store().refused).toMatchObject({ reason: "empty-page", place: at("combat") });
  }
});

// --- What was wrong and is mended is not said while it is checked again ---

test("what a new button lacked is not said once it has it, before Rust answers", async () => {
  const lacks = (sent: EditTemplate) => {
    const button = sent.buttons.find(({ id }) => id === "button_1");
    if (button === undefined) return null;
    if (button.label.trim() === "") return problem("no-name", "The button needs a name.", "button_1");
    return button.tap === null ? problem("no-action", "Choose what the button does.", "button_1") : null;
  };
  check = lacks;
  const put = (its: Partial<EditButton>) => store().change((template) => changeButton(template, "button_1", (button) => ({ ...button, ...its })));
  store().add(MENUS, 0, 2);
  await pass(CHECK_MS);
  expect(store().problem).toMatchObject({ reason: "no-name" });
  put({ row: 1, col: 1 });
  expect(store().problem, "it still has none").toMatchObject({ reason: "no-name" });
  put({ label: "Rod" });
  expect(store().problem).toBeNull();
  await pass(CHECK_MS);
  expect(store().problem).toMatchObject({ reason: "no-action" });
  // Each letter would say it again if it went and came.
  put({ label: "Rods" });
  expect(store().problem).toMatchObject({ reason: "no-action" });
  put({ tap: { kind: "keys", keys: ["x"] } });
  expect(store().problem).toBeNull();
  await pass(CHECK_MS);
  expect(store().problem).toBeNull();
  // Undone, it lacks it again, and that is said once it is known.
  store().undo();
  await pass(CHECK_MS);
  expect(store().problem).toMatchObject({ reason: "no-action" });
});

test("nor is that a page is empty or a folder has no name", async () => {
  check = (sent) => emptyPage(sent) ?? unnamed(sent);
  store().addPage(null, WORDS);
  store().addPage(null, WORDS);
  await pass(CHECK_MS);
  expect(store().problem).toMatchObject({ reason: "empty-page", place: NEW_PAGE });
  store().renamePage(at("page_2"), "Other");
  expect(store().problem, "it is of the first one").toMatchObject({ place: NEW_PAGE });
  store().add(NEW_PAGE, 0, 0);
  expect(store().problem).toBeNull();
  await pass(CHECK_MS);
  expect(store().problem).toMatchObject({ place: at("page_2") });
  await store().removePage(at("page_2"));
  expect(store().problem).toBeNull();

  store().showPage("/menus");
  store().addFolder(WORDS);
  await pass(CHECK_MS);
  expect(store().problem).toMatchObject({ reason: "no-folder-name", folder: "folder_1" });
  store().setAfterPress("folder_1", "stay");
  expect(store().problem).toMatchObject({ reason: "no-folder-name" });
  store().renameFolder("folder_1", "S");
  expect(store().problem).toBeNull();
});

// --- The folders and the other languages of a button ---

const inSpanish = (action: EditAction, its: Partial<EditButton> = {}): Partial<EditButton> => ({
  keysLanguage: "en",
  changesEveryLanguage: true,
  apart: [{ gesture: "tap", language: "es", shown: false, action }],
  ...its,
});
const editorWith = (id: string, its: Partial<EditButton>): Editor => ({
  ...EDITOR,
  template: changeButton(EDITOR.template, id, (button) => ({ ...button, ...its })),
});

test("the only way into a folder says which one it is, and nothing else does", async () => {
  check = (sent) => emptyPage(sent) ?? (buttonOf("open_raid", sent)?.place.kind === "page" && buttonOf("open_raid", sent)?.row === 1 ? null : NO_WAY_IN);
  await store().remove("open_raid");
  expect(store().refused).toMatchObject({ reason: "no-way-in", folder: "raid" });
  // It can go to another place: taking the folder away is no answer to that.
  await store().move("open_raid", { place: MENUS, row: 0, col: 2 });
  expect(store().refused).toMatchObject({ reason: "no-way-in" });
  expect(store().refused).not.toHaveProperty("folder", "raid");
  await store().remove("attack");
  expect(store().refused).toMatchObject({ reason: "empty-page" });
  expect(store().refused).not.toHaveProperty("folder", "raid");
});

test("another kind of action takes the other languages away, and undoing it brings them back", async () => {
  const goThere = goTo("combat");
  await start(editorWith("map", inSpanish(goThere, { tap: { kind: "app", action: "app.home" } })));
  const change = (its: Partial<EditButton>) => store().change((template) => changeButton(template, "map", (button) => ({ ...button, ...its })));
  change({ label: "Atlas", tap: { kind: "app", action: "app.next_page" } });
  expect(buttonOf("map")?.apart).toHaveLength(1);
  change({ tap: { kind: "keys", keys: ["h"] } });
  expect(buttonOf("map")).not.toHaveProperty("apart");
  // By now nothing of it leads there.
  await store().removePage(at("combat"));
  expect(buttonOf("map")?.tap).toEqual({ kind: "keys", keys: ["h"] });
  store().undo();
  store().undo();
  expect(buttonOf("map")?.apart).toHaveLength(1);
  await store().removePage(at("combat"));
  expect(buttonOf("map"), "in Spanish it did nothing else").toBeUndefined();
});

test("a macro is one still when it is asked whether something is cut off, or its other languages would go", async () => {
  const steps = (...all: string[]) => ({ kind: "steps" as const, steps: all.map((one) => (one.startsWith("app.") ? { kind: "app" as const, action: one } : { kind: "keys" as const, keys: [one], holdMs: null })) });
  await start(editorWith("map", inSpanish(steps("k", "app.open_folder:raid"), { tap: steps("m", "n") })));
  store().change((template) => changeButton(template, "map", (button) => ({ ...button, tap: steps("m", "o") })));
  await pass(CHECK_MS);
  invokeMock.mockClear();
  await store().remove("build");
  const sent = buttonOf("map", checked()[0].draft);
  expect(sent?.tap?.kind).toBe("steps");
  expect(sent?.apart?.[0].action).toEqual(steps("app.open_folder:raid"));
  // In the draft it is as it was.
  expect(buttonOf("map")?.tap).toEqual(steps("m", "o"));
});

test("a folder without a name is never said by its id", () => {
  store().addFolder(WORDS);
  const said = (message: string, its: Partial<EditProblem>) => asSeen(draft(), { message, original: null, ...its }, "No name").message;
  expect(said("Nothing would open the folder `folder_1`.", { reason: "no-way-in", folder: null })).toBe("Nothing would open the folder `No name`.");
  expect(said("Nothing would open the folder `Raid`.", { reason: "no-way-in", folder: null })).toBe("Nothing would open the folder `Raid`.");
  // The one that is offered is the one that is said.
  expect(said("Nothing would open the folder `Bosses`.", { reason: "no-way-in", folder: "raid" })).toBe("Nothing would open the folder `Raid`.");
  expect(said("It is too long.", { reason: "template", folder: "folder_1" })).toBe("`No name`: It is too long.");
  expect(said("The folder needs a name.", { reason: "no-folder-name", folder: "folder_1" })).toBe("The folder needs a name.");
  expect(said("The page `page_1` would have no buttons.", { reason: "empty-page", place: at("page_1", "folder_1") })).toBe("The page `No name › 1` would have no buttons.");
  expect(folderPath(draft(), "folder_1", "No name")).toBe("No name");
  store().undo();
  expect(folderPath(draft(), "folder_1", "No name"), "nor once it is gone").toBe("No name");
});

test("that a folder cannot be opened is not said once it can", async () => {
  check = (sent) => (sent.buttons.some(({ tap }) => tap?.kind === "app" && tap.action === "app.open_folder:raid") ? null : NO_WAY_IN);
  const put = (tap: EditAction) => store().change((template) => changeButton(template, "open_raid", (button) => ({ ...button, tap })));
  put({ kind: "keys", keys: ["r"] });
  await pass(CHECK_MS);
  expect(store().problem).toMatchObject({ reason: "no-way-in" });
  put({ kind: "keys", keys: ["t"] });
  expect(store().problem).toMatchObject({ reason: "no-way-in" });
  put({ kind: "steps", steps: [{ kind: "app", action: "app.open_folder:raid" }] });
  expect(store().problem).toBeNull();
});

// --- The button of a folder follows it only if they were called the same before writing ---

/** Raid called `folder`, and the button that opens it `button`. */
const calledSo = (folder: string, button: string) => {
  const { template } = editorWith("open_raid", { label: button });
  return start({ ...EDITOR, template: { ...template, folders: template.folders.map((one) => ({ ...one, name: folder })) } });
};
/** Writes each of `names` in the field of the name of Raid, as its letters come and go. */
const write = (...names: string[]) => names.forEach((name) => store().renameFolder("raid", name));
const called = () => [folderOf("raid")?.name, buttonOf("open_raid")?.label];

test("a button called as the folder is only on the way is not renamed", async () => {
  // From behind, letter by letter down to nothing and up again.
  await calledSo("Raids", "Raid");
  write("Raid", "Rai", "Ra", "R", "", "B", "Bosses");
  expect(called()).toEqual(["Bosses", "Raid"]);
  write("Raid", "Raids");
  expect(called()).toEqual(["Raids", "Raid"]);
  // From before.
  await calledSo("Rai", "Raid");
  write("Raid", "Raids");
  expect(called()).toEqual(["Raids", "Raid"]);
  // One without a name is as an empty field.
  await calledSo("R", "");
  write("", "B");
  expect(called()).toEqual(["B", ""]);
});

test("a button called as the folder follows it in every letter, also through nothing", async () => {
  await calledSo("Raid", "Raid");
  for (const name of ["Rai", "R", "", "B", "Bosses"]) {
    write(name);
    expect(called()).toEqual([name === "" ? null : name, name]);
  }
  store().undo();
  expect(called()).toEqual(["Raid", "Raid"]);
  store().redo();
  expect(called()).toEqual(["Bosses", "Bosses"]);
  // Written again after that, it is what they are called by now that counts.
  write("Boss");
  expect(called()).toEqual(["Boss", "Boss"]);
});

test("undone and done again, a button that did not follow does not", async () => {
  await calledSo("Raids", "Raid");
  write("Raid", "Rai", "Bosses");
  store().undo();
  expect(called()).toEqual(["Raids", "Raid"]);
  store().redo();
  expect(called()).toEqual(["Bosses", "Raid"]);
  write("Raid", "Rai");
  expect(called()).toEqual(["Rai", "Raid"]);
});

test("once it is no longer written, they are the same if they are called the same by then", async () => {
  const stops: [string, () => unknown][] = [
    ["leaving the field", () => store().endRename()],
    ["saving", () => store().save()],
    [
      "another folder",
      () => {
        store().addFolder(WORDS);
        store().renameFolder("folder_1", "S");
      },
    ],
  ];
  for (const [what, stop] of stops) {
    await calledSo("Raids", "Raid");
    write("Raid");
    await stop();
    write("Raider");
    expect(called(), what).toEqual(["Raider", "Raider"]);
    // And it is a step of its own.
    store().undo();
    expect(called(), what).toEqual(["Raid", "Raid"]);
  }
});

// --- The states of a button with the pages, the folders and its other languages ---

const steps = (...all: string[]): EditAction => ({
  kind: "steps",
  steps: all.map((one) => (one.startsWith("app.") ? { kind: "app", action: one } : { kind: "keys", keys: [one], holdMs: null })),
});
const stateOf = (value: string, its: Partial<EditButton["faces"][number]> = {}) => ({ value, label: null, labelLanguage: null, tap: null, look: NO_LOOK, ...its });
/** Two states, with keys of its own one and a macro the other. */
const TWO_STATES = [stateOf("on", { label: "Lit", tap: { kind: "keys", keys: ["i"] } }), stateOf("off", { tap: steps("j", "k") })];
/** Changes the state `face` of the button `id`, going on with the change before if it has the same `join`. */
const putInState = (id: string, face: number, its: Partial<EditButton["faces"][number]>, join?: string) =>
  store().change((template) => changeButton(template, id, (button) => changedFace(button, face, its)), { join });

test("what a state is written and written back is no change, also with other languages", async () => {
  // As Rust sends it, with its other languages before the last field.
  const { onPanel: seen, ...rest } = { ...EDITOR.template.buttons[0], ...inSpanish(steps("b"), { tap: steps("a") }) };
  const button = { ...rest, shows: true, faces: TWO_STATES, onPanel: seen };
  const template = { ...EDITOR.template, buttons: EDITOR.template.buttons.map((one) => (one.id === button.id ? button : one)) };
  await start({ ...EDITOR, template });
  putInState(button.id, 0, { label: "Li" });
  expect(store().dirty).toBe(true);
  putInState(button.id, 0, { label: "Lit" });
  expect(buttonOf(button.id)).toEqual(button);
  expect(store().dirty).toBe(false);
});

test("what only changes in another language is something to save", async () => {
  await start(editorWith("map", inSpanish(steps("b"), { tap: steps("a") })));
  store().change((template) => changeButton(template, "map", (button) => ({ ...button, ...inSpanish(steps("c")) })));
  expect(store().dirty).toBe(true);
  store().undo();
  expect(store().dirty).toBe(false);
});

test("a page goes with what leads there in another language, and the states of what stays are as they were", async () => {
  await start(editorWith("map", inSpanish(steps("b", "app.go_to_page:combat"), { tap: steps("a"), shows: true, faces: TWO_STATES })));
  const first = structuredClone(draft());
  await store().removePage(at("combat"));
  expect(buttonOf("map")).toMatchObject({ tap: steps("a"), faces: TWO_STATES, apart: [{ language: "es", action: steps("b") }] });
  await store().save();
  await store().open();
  // Changed once it is saved, and all of it undone.
  putInState("map", 1, { tap: null });
  expect(buttonOf("map")?.apart?.[0].action).toEqual(steps("b"));
  store().undo();
  expect(store().dirty).toBe(false);
  store().undo();
  expect(draft()).toEqual(first);
  expect(store().dirty).toBe(true);
  store().redo();
  expect(store().dirty).toBe(false);
});

test("without its tap in one language a button goes whole, with its states, and comes back with them", async () => {
  await start(editorWith("map", inSpanish(steps("app.go_to_page:combat"), { tap: steps("a"), shows: true, faces: TWO_STATES })));
  const first = structuredClone(draft());
  await store().removePage(at("combat"));
  expect(ids()).not.toContain("map");
  await store().save();
  await store().open();
  store().undo();
  expect(draft()).toEqual(first);
});

test("the letters of a folder, of a page and of a state are each undone at once", () => {
  const name = (label: string) => putInState("map", 0, { label }, "name:map:0");
  store().change((template) => changeButton(template, "map", (button) => ({ ...button, shows: true, faces: TWO_STATES })));
  write("Ra", "R");
  name("L");
  name("Li");
  write("Ri", "Rio");
  store().endRename();
  write("Rios");
  store().renamePage(at("combat"), "C");
  name("Liz");
  const now = () => [folderOf("raid")?.name, draft().pages[1].name, buttonOf("map")?.faces[0].label];
  const back = [now()];
  for (let n = 0; n < 6; n += 1) {
    store().undo();
    back.push(now());
  }
  expect(back).toEqual([
    ["Rios", "C", "Liz"],
    ["Rios", "C", "Li"],
    ["Rios", "Combat", "Li"],
    ["Rio", "Combat", "Li"],
    ["R", "Combat", "Li"],
    ["R", "Combat", "Lit"],
    ["Raid", "Combat", "Lit"],
  ]);
});

test("what is wrong in a state is said until it is known, and goes at once with its button", async () => {
  await start(editorWith("map", { shows: true, faces: TWO_STATES }));
  check = (sent) => {
    const wrong = buttonOf("map", sent)?.faces.findIndex(({ tap }) => tap?.kind === "keys" && tap.keys[0] === "x") ?? -1;
    return wrong === -1 ? null : { ...problem("template", "It is not a key.", "map"), face: wrong };
  };
  putInState("map", 1, { tap: { kind: "keys", keys: ["x"] } });
  await pass(CHECK_MS);
  expect(store().problem).toMatchObject({ button: "map", face: 1 });
  // It has a name and a tap: that is not what it lacked.
  setLabel("map", "Chart");
  expect(store().problem).toMatchObject({ button: "map", face: 1 });
  await store().removePage(at("combat"));
  expect(store().problem).toMatchObject({ button: "map", face: 1 });
  await store().remove("map");
  expect(store().problem).toBeNull();
});

/** As Rust says it: a page without buttons goes before a folder that is cut off. */
const firstWrong = (sent: EditTemplate) => emptyPage(sent) ?? firstCut(sent);

// What is put to ask about a second cut is not to fill the page that the change leaves without buttons.
test("a page is not left empty though its folder was cut off already", async () => {
  check = firstWrong;
  sendsKey("back");
  await store().remove("wolf");
  const before = structuredClone(draft());
  await store().remove("back");
  expect(draft()).toEqual(before);
  expect(store().refused).toMatchObject({ reason: "empty-page" });
});

/** `EDITOR` with only `open_raid` and `free` in its first page, and what opens the folder sends a key by now. */
const almostEmpty = async () => {
  check = firstWrong;
  await start({ ...EDITOR, template: { ...EDITOR.template, buttons: EDITOR.template.buttons.filter(({ id }) => !["build", "heal"].includes(id)) } });
  sendsKey("open_raid");
  const first = placeKey(draft().pages[0].place);
  for (const { id } of draft().buttons.filter((one) => placeKey(one.place) === first && one.id !== "map")) await store().remove(id);
  expect(draft().buttons.filter((one) => placeKey(one.place) === first).map(({ id }) => id)).toEqual(["map"]);
  expect(firstCut(draft()), "the folder is cut off").toMatchObject({ reason: "no-way-in" });
};

test("nor is the first page, with a folder that nothing opens", async () => {
  await almostEmpty();
  const before = structuredClone(draft());
  await store().remove("map");
  expect(draft()).toEqual(before);
  expect(store().refused).toMatchObject({ reason: "empty-page", place: { page: "menus" } });
});

test.each(["the first page", "a page of a folder"])("the last button of %s is not taken to another one with a folder cut off", async (where) => {
  if (where === "the first page") await almostEmpty();
  else {
    check = firstWrong;
    sendsKey("back");
    await store().remove("wolf");
  }
  const { place } = draft().pages.find((one) => one.place.kind === "page" && one.place.page === "combat")!;
  store().resize(place, 2, 2);
  const before = structuredClone(draft());
  await store().move(where === "the first page" ? "map" : "back", { place, row: 1, col: 1 });
  expect(draft()).toEqual(before);
  expect(store().refused).toMatchObject({ reason: "empty-page" });
});

test.each(["after", "before"])("a folder that is only lost with the one it is in, written %s it, is not cut off on its own", async (where) => {
  check = firstCut;
  const { template } = withVault("Vault");
  const inRaid = template.pages.find(({ place }) => place.kind === "page" && place.folder === "raid")!.place;
  // `Vault` is opened from `Raid`.
  const buttons = template.buttons.map((one) => (one.id === "open_vault" ? { ...one, place: inRaid, row: 1, col: 1 } : one));
  const folders = where === "after" ? template.folders : [...template.folders].reverse();
  await start({ ...EDITOR, template: { ...template, folders, buttons } });
  sendsKey("open_raid");
  const before = structuredClone(draft());
  await store().remove("open_vault");
  expect(draft()).toEqual(before);
  expect(store().refused).toMatchObject({ reason: "no-way-in" });
  expect((store().refused as EditProblem).message).toContain("`Vault`");
});
