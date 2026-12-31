import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { afterEach, beforeEach, expect, test, vi } from "vitest";

import {
  type AfterClose,
  closeSettings,
  type EditProblem,
  type Editor,
  type EditTemplate,
  onSettingsCloseAsked,
} from "../adapters/panelApi";
import editorFixture from "../testing/fixtures/editor.json";
import { changeButton, useEditorStore } from "./editorStore";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn() }));

const invokeMock = vi.mocked(invoke);
const listenMock = vi.mocked(listen);

/** How long after the last change the draft is checked. */
const CHECK_MS = 150;

const EDITOR = editorFixture as Editor;
const OTHER: Editor = { ...EDITOR, key: "other.yaml", label: "other", revision: 7, bases: [7] };

const NO_KEY: EditProblem = {
  message: "The key is not one.",
  original: null,
  reason: "bad-keys",
  button: "map",
  face: null,
  gesture: "tap",
  step: null,
};

/** The template the panel has, as its file is now. */
let onPanel: Editor;
/** What `check_edit` answers. */
let check: () => Promise<EditProblem | null>;
/** Why `save_edit` refuses, if it does. */
let refuse: { message: string; original: null; changed: boolean } | null;

/** What each `cmd` was sent, in order. */
const sent = <T>(cmd: string): T[] =>
  invokeMock.mock.calls.filter(([name]) => name === cmd).map(([, args]) => structuredClone(args) as T);

type SentDraft = { key: string | null; revision: number; draft: EditTemplate; asCopy?: boolean };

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
    case "check_edit":
      return check();
    case "save_edit": {
      if (refuse !== null) throw refuse;
      const { key, revision, draft } = structuredClone(args) as SentDraft;
      const copy = key?.startsWith("builtin:") === true;
      const saved = {
        key: copy ? "editor 2/" : key,
        label: copy ? "editor 2/" : "editor",
        revision: revision + 1,
      };
      const bases = [...onPanel.bases, saved.revision];
      if (key === onPanel.key) onPanel = { ...onPanel, ...saved, bases, own: true, copyName: null, template: draft };
      return { ...saved, notShown: null, still: null, pictures: {}, left: null };
    }
    case "editor_unsaved":
    case "close_settings":
      return null;
    default:
      throw new Error(`unexpected command ${cmd}`);
  }
}

const store = () => useEditorStore.getState();

const buttonOf = (template: EditTemplate | null, id: string) => template?.buttons.find((button) => button.id === id);

/** The keys the button `id` taps in the draft. */
const keysOf = (id: string, template = store().template): string[] | null => {
  const tap = buttonOf(template, id)?.tap;
  return tap?.kind === "keys" ? tap.keys : null;
};
const labelOf = (id: string) => buttonOf(store().template, id)?.label;

const setKey = (id: string, key: string) =>
  store().change((template) => changeButton(template, id, (button) => ({ ...button, tap: { kind: "keys", keys: [key] } })));

const setLabel = (id: string, label: string, join?: string) =>
  store().change(
    (template) => changeButton(template, id, (button) => ({ ...button, label })),
    join === undefined ? undefined : { join },
  );

const pass = (ms: number) => vi.advanceTimersByTimeAsync(ms);

beforeEach(async () => {
  vi.useFakeTimers();
  onPanel = structuredClone(EDITOR);
  check = () => Promise.resolve(null);
  refuse = null;
  invokeMock.mockReset();
  invokeMock.mockImplementation(backend);
  listenMock.mockReset();
  listenMock.mockResolvedValue(() => {});
  useEditorStore.setState(useEditorStore.getInitialState(), true);
  await store().open();
  await pass(CHECK_MS);
  invokeMock.mockClear();
});

afterEach(() => {
  vi.clearAllTimers();
  vi.useRealTimers();
});

test("what has just been opened has nothing to undo, to save or wrong", () => {
  expect(store()).toMatchObject({ canUndo: false, canRedo: false, dirty: false, problem: null, asking: false });
  store().undo();
  store().redo();
  expect(store().template).toEqual(EDITOR.template);
});

test("each change is undone and redone in its order", () => {
  setKey("map", "h");
  setKey("map", "j");
  expect(store()).toMatchObject({ canUndo: true, canRedo: false, dirty: true });

  store().undo();
  expect(keysOf("map")).toEqual(["h"]);
  expect(store()).toMatchObject({ canUndo: true, canRedo: true, dirty: true });
  store().undo();
  expect(store().template).toEqual(EDITOR.template);
  expect(store()).toMatchObject({ canUndo: false, canRedo: true, dirty: false });

  store().redo();
  expect(keysOf("map")).toEqual(["h"]);
  store().redo();
  expect(keysOf("map")).toEqual(["j"]);
  expect(store()).toMatchObject({ canUndo: true, canRedo: false, dirty: true });
});

test("a change after undoing leaves nothing to redo", () => {
  setKey("map", "h");
  store().undo();
  setKey("map", "k");
  expect(store().canRedo).toBe(false);
  store().redo();
  expect(keysOf("map")).toEqual(["k"]);
  store().undo();
  expect(keysOf("map")).toEqual(["m"]);
});

test("what was done is still undone when the file says it in its own way", async () => {
  setKey("map", "h");
  // As when the size of a page is written: it is the least one from then on.
  invokeMock.mockImplementation(async (cmd, args) => {
    const answer = await backend(cmd, args);
    if (cmd === "save_edit") onPanel.template.pages[0].minRows = 5;
    return answer;
  });
  await store().save();
  expect(store().template?.pages[0].minRows).toBe(5);
  expect(store()).toMatchObject({ dirty: false, canUndo: true });

  // Another template there by its own hand is another story.
  onPanel.template.pages[0].minRows = 6;
  await store().open();
  expect(store()).toMatchObject({ dirty: false, canUndo: false });
});

test("undo_after_saving_goes_back", async () => {
  setKey("map", "h");
  await store().save();
  expect(store()).toMatchObject({ dirty: false, canUndo: true });
  // The panel changes when it is saved, and the template is opened again.
  await store().open();
  expect(store().canUndo).toBe(true);

  store().undo();
  expect(keysOf("map")).toEqual(["m"]);
  expect(store()).toMatchObject({ dirty: true, canRedo: true });

  // What was undone is a change like any other: it is saved over what there is now.
  await store().save();
  const saves = sent<SentDraft>("save_edit");
  expect(saves.map(({ revision, draft }) => [revision, keysOf("map", draft)])).toEqual([
    [1, ["h"]],
    [2, ["m"]],
  ]);
  expect(store().dirty).toBe(false);

  store().redo();
  expect(keysOf("map")).toEqual(["h"]);
  expect(store().dirty).toBe(true);
});

test("undoing goes on after a template of Plinth is saved in a copy", async () => {
  onPanel = { ...structuredClone(EDITOR), key: "builtin:editor.yaml", own: false, copyName: "editor 2" };
  await store().open();
  setKey("map", "h");
  await store().save();
  await store().open();
  expect(store().editor?.key).toBe("editor 2/");

  store().undo();
  expect(keysOf("map")).toEqual(["m"]);
  expect(store().dirty).toBe(true);
});

test("undo and redo bring back the button and its page", () => {
  store().choose("map");
  setKey("map", "h");
  store().choose("attack");
  expect(store()).toMatchObject({ chosen: "attack", page: "/combat" });

  store().undo();
  expect(store()).toMatchObject({ chosen: "map", page: "/menus" });
  store().choose("attack");
  store().redo();
  expect(store()).toMatchObject({ chosen: "map", page: "/menus" });
  expect(keysOf("map")).toEqual(["h"]);
});

test("discarding_can_be_undone", () => {
  setKey("map", "h");
  setKey("build", "j");
  store().discard();
  expect(store().template).toEqual(EDITOR.template);
  expect(store()).toMatchObject({ dirty: false, canUndo: true });

  store().undo();
  expect([keysOf("map"), keysOf("build")]).toEqual([["h"], ["j"]]);
  expect(store()).toMatchObject({ dirty: true, canRedo: true });
  // It was one more change: those before it are still there.
  store().undo();
  expect([keysOf("map"), keysOf("build")]).toEqual([["h"], ["b"]]);

  store().redo();
  store().redo();
  expect(store().template).toEqual(EDITOR.template);
  expect(store().dirty).toBe(false);
});

test("discarding goes back to what was saved last, not to what was opened", async () => {
  setKey("map", "h");
  await store().save();
  setKey("map", "j");
  store().discard();
  expect(keysOf("map")).toEqual(["h"]);
  expect(store().dirty).toBe(false);
});

test("typing_a_name_is_one_step", () => {
  setKey("build", "j");
  for (const typed of ["N", "Ne", "New"]) setLabel("map", typed, "label map");
  expect(labelOf("map")).toBe("New");

  store().undo();
  expect(labelOf("map")).toBe("Map");
  expect(keysOf("build"), "what was done before is another step").toEqual(["j"]);
  store().redo();
  expect(labelOf("map")).toBe("New");
});

const setSize = (id: string, rowSpan: number, join: string) =>
  store().change((template) => changeButton(template, id, (button) => ({ ...button, rowSpan })), { join });

test("what is typed and put back as it was leaves nothing to undo", () => {
  for (const typed of ["Mapa", "Mapas", "Mapa", "Map"]) setLabel("map", typed, "label map");
  expect(store()).toMatchObject({ canUndo: false, dirty: false });
  // A number too, over what was done before, which is what is undone then.
  setKey("build", "j");
  for (const rows of [2, 3, 1]) setSize("map", rows, "size map");
  expect(store().canUndo).toBe(true);
  store().undo();
  expect(keysOf("build")).toEqual(["b"]);
  expect(store()).toMatchObject({ canUndo: false, dirty: false });
});

test("what goes on being typed after it was as before is a step of its own", () => {
  setKey("build", "j");
  for (const typed of ["Ma", "Map", "Mapa", "Mapas"]) setLabel("map", typed, "label map");
  store().undo();
  expect(labelOf("map")).toBe("Map");
  expect(keysOf("build"), "the one before is another").toEqual(["j"]);
  store().redo();
  expect(labelOf("map")).toBe("Mapas");
});

test("only what is typed in the same place is one step", () => {
  setLabel("map", "A", "label map");
  setLabel("build", "B", "label build");
  store().undo();
  expect([labelOf("map"), labelOf("build")]).toEqual(["A", "Build"]);
  store().undo();
  expect(labelOf("map")).toBe("Map");

  // Without a place, each one is a step.
  setLabel("map", "A");
  setLabel("map", "AB");
  store().undo();
  expect(labelOf("map")).toBe("A");
});

for (const { name, between } of [
  { name: "choosing a button", between: () => store().choose("build") },
  { name: "saving", between: () => store().save() },
  {
    name: "undoing and redoing",
    between: () => {
      store().undo();
      store().redo();
    },
  },
]) {
  test(`${name} ends what is being typed`, async () => {
    setLabel("map", "A", "label map");
    await between();
    setLabel("map", "AB", "label map");
    store().undo();
    expect(labelOf("map")).toBe("A");
  });
}

test("the draft is checked 150 ms after the last change, once", async () => {
  setKey("map", "h");
  await pass(CHECK_MS - 50);
  setKey("map", "j");
  await pass(CHECK_MS - 1);
  expect(sent("check_edit")).toEqual([]);

  await pass(1);
  const checks = sent<SentDraft>("check_edit");
  expect(checks.map(({ key, revision, draft }) => [key, revision, keysOf("map", draft)])).toEqual([
    ["editor.yaml", 1, ["j"]],
  ]);
  await pass(10 * CHECK_MS);
  expect(sent("check_edit")).toHaveLength(1);
});

test("a draft with nothing to save is not checked", async () => {
  setKey("map", "h");
  store().undo();
  await pass(10 * CHECK_MS);
  expect(sent("check_edit")).toEqual([]);
});

test("what is wrong is known, stops the saving, and goes once it is put right", async () => {
  check = () => Promise.resolve(NO_KEY);
  setKey("map", "h");
  await pass(CHECK_MS);
  expect(store().problem).toEqual(NO_KEY);
  await store().save();
  expect(sent("save_edit")).toEqual([]);
  expect(store().dirty).toBe(true);

  check = () => Promise.resolve(null);
  setKey("map", "j");
  await pass(CHECK_MS);
  expect(store().problem).toBeNull();
  await store().save();
  expect(sent<SentDraft>("save_edit").map(({ draft }) => keysOf("map", draft))).toEqual([["j"]]);
});

test("undoing what was wrong leaves nothing wrong, and redoing it does", async () => {
  check = () => Promise.resolve(NO_KEY);
  setKey("map", "h");
  await pass(CHECK_MS);
  store().undo();
  await pass(CHECK_MS);
  expect(store().problem).toBeNull();
  store().redo();
  await pass(CHECK_MS);
  expect(store().problem).toEqual(NO_KEY);
});

for (const { name, first, second } of [
  { name: "an_old_check_is_ignored", first: NO_KEY, second: null },
  { name: "an old check does not take away what is wrong now", first: null, second: NO_KEY },
]) {
  test(name, async () => {
    const answers: ((problem: EditProblem | null) => void)[] = [];
    check = () => new Promise((answer) => answers.push(answer));
    setKey("map", "h");
    await pass(CHECK_MS);
    setKey("map", "j");
    await pass(CHECK_MS);
    expect(answers).toHaveLength(2);

    answers[1](second);
    await pass(0);
    expect(store().problem).toEqual(second);
    answers[0](first);
    await pass(0);
    expect(store().problem).toEqual(second);
  });
}

test("what is wrong is asked again when the panel changes, which may have mended it", async () => {
  check = async () => NO_KEY;
  setKey("map", "h");
  await pass(CHECK_MS);
  expect(store().problem).toEqual(NO_KEY);

  // The panel has another template, where this one no longer has to fit.
  onPanel = OTHER;
  check = async () => null;
  await store().open();
  await pass(CHECK_MS);
  expect(store().problem).toBeNull();
  expect(keysOf("map")).toEqual(["h"]);
});

test("a check that answers after another change says nothing of it", async () => {
  let answer: (problem: EditProblem | null) => void = () => {};
  check = () => new Promise((done) => (answer = done));
  setKey("map", "h");
  await pass(CHECK_MS);
  // Not checked yet itself.
  setKey("map", "j");
  answer(NO_KEY);
  await pass(0);
  expect(store().problem).toBeNull();
});

test("Rust is told each time there begins or stops being something to save", async () => {
  const told = () => sent<{ unsaved: boolean }>("editor_unsaved").map(({ unsaved }) => unsaved);
  setKey("map", "h");
  setKey("map", "j");
  await pass(0);
  expect(told()).toEqual([true]);
  store().discard();
  await pass(0);
  expect(told()).toEqual([true, false]);
  store().undo();
  await pass(0);
  expect(told()).toEqual([true, false, true]);
  await store().save();
  await pass(0);
  expect(told()).toEqual([true, false, true, false]);
});

test("another template on the panel leaves a draft with changes where it is", async () => {
  setKey("map", "h");
  onPanel = structuredClone(OTHER);
  await store().open();
  expect(store().editor?.key).toBe("editor.yaml");
  expect(keysOf("map")).toEqual(["h"]);
  expect(store()).toMatchObject({ dirty: true, canUndo: true, onPanel: { key: "other.yaml", label: "other" } });

  // It is saved in its own file, with its own number.
  await store().save();
  expect(sent<SentDraft>("save_edit").map(({ key, revision }) => [key, revision])).toEqual([["editor.yaml", 1]]);
});

test("without changes the one on the panel is opened, with nothing to undo", async () => {
  setKey("map", "h");
  setKey("map", "j");
  await store().save();
  store().undo();
  store().redo();
  expect(store()).toMatchObject({ dirty: false, canUndo: true });

  onPanel = structuredClone(OTHER);
  await store().open();
  expect(store()).toMatchObject({
    editor: { key: "other.yaml", revision: 7 },
    onPanel: { key: "other.yaml", label: "other" },
    canUndo: false,
    canRedo: false,
    dirty: false,
  });
  store().undo();
  expect(keysOf("map")).toEqual(["m"]);
});

test("leaving without changes asks nothing", () => {
  const then = vi.fn();
  store().leave(then);
  expect(then).toHaveBeenCalledTimes(1);
  expect(store().asking).toBe(false);
});

test("staying keeps the draft and forgets what was going to be done", async () => {
  const then = vi.fn();
  setKey("map", "h");
  store().leave(then);
  expect(store().asking).toBe(true);
  expect(then).not.toHaveBeenCalled();

  await store().answer("stay");
  expect(store()).toMatchObject({ asking: false, dirty: true });
  expect(keysOf("map")).toEqual(["h"]);
  await store().save();
  store().discard();
  await pass(CHECK_MS);
  expect(then).not.toHaveBeenCalled();
});

test("discarding leaves with nothing saved", async () => {
  const then = vi.fn(() => store().dirty);
  setKey("map", "h");
  store().leave(then);
  await store().answer("discard");
  expect(then).toHaveBeenCalledTimes(1);
  expect(then, "the draft was dropped before").toHaveReturnedWith(false);
  expect(store().asking).toBe(false);
  expect(sent("save_edit")).toEqual([]);
});

test("saving leaves once it is saved", async () => {
  const then = vi.fn(() => sent<SentDraft>("save_edit").map(({ draft }) => keysOf("map", draft)));
  setKey("map", "h");
  store().leave(then);
  await store().answer("save");
  expect(then).toHaveBeenCalledTimes(1);
  expect(then).toHaveReturnedWith([["h"]]);
  expect(store()).toMatchObject({ asking: false, dirty: false });
});

test("what could not be saved does not leave", async () => {
  const then = vi.fn();
  refuse = { message: "The disk is full.", original: null, changed: false };
  setKey("map", "h");
  store().leave(then);
  await store().answer("save");
  expect(sent("save_edit")).toHaveLength(1);
  expect(then).not.toHaveBeenCalled();
  expect(store().error?.message).toBe("The disk is full.");
  expect(store().dirty).toBe(true);
});

test("something wrong is neither saved nor left", async () => {
  const then = vi.fn();
  check = () => Promise.resolve(NO_KEY);
  setKey("map", "h");
  await pass(CHECK_MS);
  store().leave(then);
  await store().answer("save");
  expect(sent("save_edit")).toEqual([]);
  expect(then).not.toHaveBeenCalled();
  expect(store().dirty).toBe(true);
});

test("the window is told what was asked, and Rust what to do after closing", async () => {
  const then: AfterClose = { kind: "template", key: "other.yaml" };
  const asked = vi.fn();
  await onSettingsCloseAsked(asked);
  const [event, handler] = listenMock.mock.calls[0];
  expect(event).toBe("settings-close-asked");
  handler({ event, id: 1, payload: then });
  expect(asked.mock.calls[0][0]).toEqual(then);

  await closeSettings(then);
  expect(sent("close_settings")).toEqual([{ then }]);
});

test("a file that cannot be read again leaves the changes, to save them in a copy", async () => {
  await useEditorStore.getState().open();
  useEditorStore.getState().change((template) => changeButton(template, "map", (map) => ({ ...map, label: "Atlas" })));
  const { template } = useEditorStore.getState();
  refuse = { message: "It changed.", original: null, changed: true };
  await useEditorStore.getState().save();
  expect(useEditorStore.getState().changedOutside).toBe(true);

  const broken = { message: "It is not YAML.", original: null };
  invokeMock.mockImplementation((cmd, args) => (cmd === "open_editor" ? Promise.reject(broken) : backend(cmd, args)));
  await useEditorStore.getState().readAgain();

  expect(useEditorStore.getState()).toMatchObject({ template, dirty: true, changedOutside: true, error: broken });
});

/** Rust asks for `names`, one each time, before a template of a single file is a folder; then it saves it. */
function needsFolder(...names: string[]) {
  invokeMock.mockImplementation(async (cmd: string, args: unknown) => {
    const { folder } = (args ?? {}) as { folder?: string | null };
    if (cmd !== "save_edit" || names.length === 0) return backend(cmd, args);
    if (folder === names[0] && names.length === 1) return backend(cmd, args);
    if (folder === names[0]) names.shift();
    throw { message: "It has to be a folder.", original: null, changed: false, becomesFolder: names[0] };
  });
}
const folders = () => sent<{ folder?: string | null }>("save_edit").map(({ folder }) => folder ?? null);

test("saving waits until the folder is accepted, and then goes on", async () => {
  needsFolder("mine");
  setKey("map", "h");
  const saving = store().save();
  await pass(0);
  expect(store()).toMatchObject({ askingFolder: "mine", error: null, dirty: true, changedOutside: false });
  expect(folders()).toEqual([null]);
  store().answerFolder(true);
  await saving;
  expect(folders()).toEqual([null, "mine"]);
  expect(store()).toMatchObject({ askingFolder: null, error: null, dirty: false, saving: false });
});

test("without the folder nothing is saved and the changes stay", async () => {
  needsFolder("mine");
  setKey("map", "h");
  const saving = store().save();
  await pass(0);
  store().answerFolder(false);
  await saving;
  expect(folders()).toEqual([null]);
  expect(store()).toMatchObject({ askingFolder: null, error: null, dirty: true, saving: false, canUndo: true, justSaved: null });
  expect(keysOf("map")).toEqual(["h"]);
  // It is asked again the next time.
  void store().save();
  await pass(0);
  expect(store().askingFolder).toBe("mine");
});

test("a folder that has another name by then is asked again", async () => {
  needsFolder("mine", "mine 2");
  setKey("map", "h");
  const saving = store().save();
  await pass(0);
  store().answerFolder(true);
  await pass(0);
  expect(store().askingFolder).toBe("mine 2");
  store().answerFolder(true);
  await saving;
  expect(folders()).toEqual([null, "mine", "mine 2"]);
  expect(store().dirty).toBe(false);
});

test.each([
  ["leaves once the folder is accepted", true],
  ["does not leave without the folder", false],
])("saving to leave %s", async (_, yes) => {
  needsFolder("mine");
  setKey("map", "h");
  const then = vi.fn();
  store().leave(then);
  const answering = store().answer("save");
  await pass(0);
  expect(store().askingFolder).toBe("mine");
  expect(then).not.toHaveBeenCalled();
  store().answerFolder(yes);
  await answering;
  expect(then).toHaveBeenCalledTimes(yes ? 1 : 0);
  expect(store()).toMatchObject({ asking: false, askingFolder: null, dirty: !yes });
});

// Closing the window asks of the changes, and there are none once they are saved.
test.each([
  ["once it is accepted there is nothing to ask", true],
  ["without it the changes stay, and nobody leaves", false],
])("leaving while the folder is asked: %s", async (_, yes) => {
  needsFolder("mine");
  setKey("map", "h");
  const then = vi.fn();
  const saving = store().save();
  await pass(0);
  expect(store().askingFolder).toBe("mine");
  store().leave(then);
  store().answerFolder(yes);
  await saving;
  await pass(0);
  expect(store()).toMatchObject({ askingFolder: null, saving: false, dirty: !yes });
  if (yes) expect(store().asking).toBe(false);
  else expect(then).not.toHaveBeenCalled();
  expect(folders()).toEqual(yes ? [null, "mine"] : [null]);
});

test("what was asked to leave goes on once the folder is accepted, one time", async () => {
  needsFolder("mine");
  setKey("map", "h");
  const then = vi.fn();
  const saving = store().save();
  await pass(0);
  store().leave(then);
  store().answerFolder(true);
  await saving;
  expect(then).toHaveBeenCalledTimes(1);
  // Nothing is left of it for the next time.
  invokeMock.mockImplementation(backend);
  setKey("map", "j");
  await store().save();
  expect(then).toHaveBeenCalledTimes(1);
});

// Rust says that the panel changed before it answers that it was saved: the panel shows what was saved.
test("the panel telling of the copy first does not make it another template", async () => {
  onPanel = { ...EDITOR, key: "builtin:editor/", own: false, copyName: "editor 2" };
  useEditorStore.setState(useEditorStore.getInitialState(), true);
  await store().open();
  invokeMock.mockImplementation(async (cmd: string, args: unknown) => {
    const answer = await backend(cmd, args);
    if (cmd === "save_edit") {
      void store().open();
      await pass(0);
      expect(store().onPanel?.key).toBe("editor 2/");
    }
    return answer;
  });
  setKey("map", "h");
  await store().save();
  expect(store().justSaved).toMatchObject({ copy: true, away: false, name: "editor 2" });
});
