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
  place: null,
  folder: null,
};

/** The template the panel has, as its file is now. */
let onPanel: Editor;
/** What `copy_name` answers. */
let copyName: string;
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
    case "copy_name":
      return copyName;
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
  copyName = "Editor 2";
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

test("a new title is the one of the template that is changed, with its draft as it was", async () => {
  setKey("map", "h");
  onPanel = { ...onPanel, label: "Mist" };
  await store().readPanel();
  expect(store().editor?.label).toBe("Mist");
  expect(store()).toMatchObject({ dirty: true, canUndo: true });
  expect(keysOf("map")).toEqual(["h"]);

  // With another one on the panel, it is not called as that one.
  onPanel = OTHER;
  await store().readPanel();
  expect(store().editor?.label).toBe(EDITOR.label);
});

/** The templates Rust keeps open: the last four, as `KEPT` says. */
const KEPT = 4;

test("the draft of one of Plinth can be saved after others go by on the panel", async () => {
  const kept: (string | null)[] = [];
  invokeMock.mockImplementation(async (cmd, args) => {
    if (cmd === "open_editor") {
      const at = kept.indexOf(onPanel.key);
      if (at >= 0) kept.splice(at, 1);
      kept.push(onPanel.key);
      if (kept.length > KEPT) kept.shift();
    }
    if (cmd === "save_edit" && !kept.includes((args as SentDraft).key)) throw { message: "changed", original: null, changed: true };
    return backend(cmd, args);
  });
  const ofPlinth: Editor = { ...structuredClone(EDITOR), key: "builtin:editor.yaml", own: false, copyName: "Editor 2" };
  onPanel = ofPlinth;
  await store().open();
  setKey("map", "h");
  for (const n of [1, 2, 3, 4]) {
    onPanel = { ...structuredClone(OTHER), key: `other ${n}/` };
    await store().open();
    await pass(CHECK_MS);
  }
  await store().save();
  expect(store()).toMatchObject({ error: null, changedOutside: false });
  expect(sent("save_edit")).toHaveLength(1);
});

test("what the copy would be called is read again with changes, which stay", async () => {
  onPanel = { ...structuredClone(EDITOR), key: "builtin:editor.yaml", own: false, copyName: "Editor 2" };
  await store().open();
  setKey("map", "h");
  // Another copy took that title meanwhile.
  copyName = "Editor 3";
  invokeMock.mockClear();
  await store().open();
  await pass(0);
  expect(store().editor?.copyName).toBe("Editor 3");
  expect(store().dirty).toBe(true);
  expect(keysOf("map")).toEqual(["h"]);
  expect(sent("copy_name")).toEqual([{ key: "builtin:editor.yaml" }]);

  // One of the user's has none.
  onPanel = structuredClone(EDITOR);
  store().discard();
  await store().open();
  setKey("map", "h");
  invokeMock.mockClear();
  await store().open();
  await pass(0);
  expect(sent("copy_name")).toEqual([]);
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

test("a template that is deleted takes its draft with it, and what the panel has is opened", async () => {
  setKey("map", "h");
  setLabel("map", "Atlas");
  store().undo();
  await pass(CHECK_MS);
  expect(store()).toMatchObject({ dirty: true, canUndo: true, canRedo: true });
  invokeMock.mockClear();

  onPanel = structuredClone(OTHER);
  store().forgetTemplate("editor.yaml");
  await pass(CHECK_MS);

  expect(store().editor?.key).toBe("other.yaml");
  expect(store().template).toEqual(OTHER.template);
  expect(store()).toMatchObject({ dirty: false, canUndo: false, canRedo: false, problem: null, error: null, justSaved: null });
  expect(sent("save_edit")).toEqual([]);
  // Nothing is asked before closing, nor before another template.
  expect(sent("editor_unsaved")).toEqual([{ unsaved: false }]);
  const then = vi.fn();
  store().leave(then);
  expect(then).toHaveBeenCalledTimes(1);
  // And there is nothing to go back to.
  store().undo();
  store().redo();
  expect(store().template).toEqual(OTHER.template);
});

test("one restored after it was deleted is opened as its file is, with nothing to undo", async () => {
  setKey("map", "h");
  await store().save();
  expect(store()).toMatchObject({ dirty: false, canUndo: true });
  const saved = structuredClone(onPanel);

  onPanel = structuredClone(OTHER);
  store().forgetTemplate("editor.yaml");
  await pass(CHECK_MS);
  onPanel = saved;
  await store().open();

  expect(store().editor?.key).toBe("editor.yaml");
  expect(keysOf("map")).toEqual(["h"]);
  expect(store()).toMatchObject({ dirty: false, canUndo: false, canRedo: false });
});

test("the changes are not kept for one that is deleted, even if no other can be opened", async () => {
  setKey("map", "h");
  const broken = { message: "It is not YAML.", original: null };
  invokeMock.mockImplementation((cmd, args) => (cmd === "open_editor" ? Promise.reject(broken) : backend(cmd, args)));
  store().forgetTemplate("editor.yaml");
  await pass(CHECK_MS);
  expect(store()).toMatchObject({ dirty: false, canUndo: false, error: broken });
  await store().save();
  expect(sent("save_edit")).toEqual([]);
});

test("what was done to one that is deleted cannot be undone, even if no other can be opened", async () => {
  setKey("map", "h");
  invokeMock.mockImplementation((cmd, args) =>
    cmd === "open_editor" ? Promise.reject({ message: "It is not YAML.", original: null }) : backend(cmd, args),
  );
  store().forgetTemplate("editor.yaml");
  await pass(CHECK_MS);
  store().undo();
  expect(store()).toMatchObject({ editor: null, template: null, dirty: false, canRedo: false });
});

test("another template that is deleted leaves the draft as it is", async () => {
  setKey("map", "h");
  setLabel("map", "Atlas");
  store().undo();
  await pass(CHECK_MS);
  const { editor, template, base, chosen, page } = store();
  for (const key of ["other.yaml", "editor/", "builtin:editor.yaml"]) store().forgetTemplate(key);
  await pass(CHECK_MS);
  expect(store()).toMatchObject({ editor, template, base, chosen, page, dirty: true, canUndo: true, canRedo: true });
  store().redo();
  expect(labelOf("map")).toBe("Atlas");
  store().undo();
  store().undo();
  expect(keysOf("map")).toEqual(["m"]);
  expect(store().dirty).toBe(false);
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

/** The template, called `Mist`, is the folder `mine/` once that is accepted; `list` is what the panel says of it. */
function becomesAFolder() {
  needsFolder("mine");
  const asking = invokeMock.getMockImplementation() as typeof backend;
  invokeMock.mockImplementation(async (cmd: string, args: unknown) => {
    const answer = await asking(cmd, args);
    if (cmd !== "save_edit") return answer;
    const now = { key: "mine/", label: "Mist" };
    onPanel = { ...onPanel, ...now };
    return { ...(answer as object), ...now };
  });
}

test("what is said of a new folder is its name, and not the title of the template", async () => {
  becomesAFolder();
  setKey("map", "h");
  const saving = store().save();
  await pass(0);
  store().answerFolder(true);
  await saving;
  expect(store().editor).toMatchObject({ key: "mine/", label: "Mist" });
  expect(store().justSaved).toMatchObject({ name: "Mist", folder: "mine", copy: false });
});

test("what waited for the changes has the key the template has once it is a folder", async () => {
  becomesAFolder();
  setKey("map", "h");
  const then = vi.fn((now: (key: string) => string) => ["editor.yaml", "other.yaml"].map(now));
  store().leave(then);
  const answering = store().answer("save");
  await pass(0);
  store().answerFolder(true);
  await answering;
  expect(then).toHaveReturnedWith(["mine/", "other.yaml"]);

  // Only of what was saved then: with nothing to save, each key is as it is.
  then.mockClear();
  store().leave(then);
  expect(then).toHaveReturnedWith(["editor.yaml", "other.yaml"]);
  // Nor is it said of a later question, which saves nothing.
  setKey("map", "j");
  store().leave(then);
  await store().answer("discard");
  expect(then).toHaveLastReturnedWith(["editor.yaml", "other.yaml"]);
});

test("a template deleted while its folder is asked takes the question with it", async () => {
  needsFolder("mine");
  setKey("map", "h");
  const saving = store().save();
  await pass(0);
  expect(store().askingFolder).toBe("mine");

  onPanel = structuredClone(OTHER);
  store().forgetTemplate("editor.yaml");
  await saving;
  await pass(CHECK_MS);

  expect(folders(), "it is not saved again").toEqual([null]);
  expect(store()).toMatchObject({ askingFolder: null, saving: false, error: null, changedOutside: false, dirty: false });
  expect(store().editor?.key, "what the panel has is opened").toBe("other.yaml");
  // An answer that comes late is of nothing.
  store().answerFolder(true);
  await pass(0);
  expect(folders()).toEqual([null]);
});

test("what comes of saving one that was deleted meanwhile is not said of the next one", async () => {
  for (const refused of [true, false]) {
    setKey("map", refused ? "h" : "j");
    let end = () => {};
    const held = new Promise<void>((resolve) => (end = resolve));
    invokeMock.mockImplementation(async (cmd: string, args: unknown) => {
      if (cmd !== "save_edit") return backend(cmd, args);
      await held;
      if (refused) throw { message: "It changed.", original: null, changed: true };
      return { key: "editor.yaml", label: "editor", revision: 99, notShown: null, still: null, pictures: {}, left: null };
    });
    const said: unknown[] = [];
    const stop = useEditorStore.subscribe(({ error }) => {
      if (error !== null) said.push(error);
    });
    const saving = store().save();
    await pass(0);
    const before = onPanel;
    onPanel = structuredClone(OTHER);
    store().forgetTemplate("editor.yaml");
    end();
    await saving;
    await pass(CHECK_MS);
    expect(store()).toMatchObject({ editor: { key: "other.yaml", revision: 7 }, error: null, changedOutside: false, justSaved: null });
    stop();
    expect(said, "not even for a moment").toEqual([]);
    onPanel = before;
    await store().open();
  }
});

test.each([
  ["with the question of the changes open", false],
  ["with that of the folder over it", true],
])("what waits goes on when the template is deleted %s", async (_, withFolder) => {
  needsFolder("mine");
  setKey("map", "h");
  const then = vi.fn();
  store().leave(then);
  const answering = withFolder ? store().answer("save") : Promise.resolve();
  await pass(0);

  onPanel = structuredClone(OTHER);
  store().forgetTemplate("editor.yaml");
  await answering;
  await pass(CHECK_MS);

  expect(then).toHaveBeenCalledTimes(1);
  expect(store()).toMatchObject({ asking: false, askingFolder: null, dirty: false });
  expect(store().editor?.key).toBe("other.yaml");
});

test("what is asked to leave while the folder is asked has the key the template has then", async () => {
  becomesAFolder();
  setKey("map", "h");
  const then = vi.fn((now: (key: string) => string) => ["editor.yaml", "other.yaml"].map(now));
  const saving = store().save();
  await pass(0);
  store().leave(then);
  store().answerFolder(true);
  await saving;
  expect(then).toHaveBeenCalledTimes(1);
  expect(then).toHaveReturnedWith(["mine/", "other.yaml"]);
});

test("nor does it wait for a template that is deleted before the folder is answered", async () => {
  needsFolder("mine");
  setKey("map", "h");
  const then = vi.fn();
  const saving = store().save();
  await pass(0);
  store().leave(then);
  expect(store()).toMatchObject({ asking: true, askingFolder: "mine" });

  onPanel = structuredClone(OTHER);
  store().forgetTemplate("editor.yaml");
  await saving;
  await pass(CHECK_MS);

  expect(then).toHaveBeenCalledTimes(1);
  expect(store()).toMatchObject({ asking: false, askingFolder: null, saving: false, dirty: false });
  expect(store().editor?.key).toBe("other.yaml");
});

/**
 * `editor.yaml` is the folder `mine/` once that is accepted and the test ends the saving; it is one from then on, and
 * asks for nothing more. `order` has what was asked of Rust since then, one after the other.
 */
function becomesAFolderWhenLetGo() {
  let end = () => {};
  const held = new Promise<void>((resolve) => (end = resolve));
  const order: string[] = [];
  let isSaved = false;
  invokeMock.mockImplementation(async (cmd: string, args: unknown) => {
    if (isSaved) order.push(cmd);
    const { key, folder } = (args ?? {}) as { key?: string | null; folder?: string | null };
    if (cmd !== "save_edit" || key !== "editor.yaml") return backend(cmd, args);
    if (folder !== "mine") throw { message: "It has to be a folder.", original: null, changed: false, becomesFolder: "mine" };
    await held;
    const answer = await backend(cmd, args);
    const now = { key: "mine/", label: "Mist" };
    onPanel = { ...onPanel, ...now };
    isSaved = true;
    return { ...(answer as object), ...now };
  });
  return { end, order };
}
/** What waits for the changes, and the keys it is given: that of the template, and that of another one. */
const waiting = () => vi.fn((now: (key: string) => string) => ["editor.yaml", "other.yaml"].map(now));

// The template is picked in the tray while it is being made a folder, and there is a change more by the time it is one:
// what to do with that one is asked, and the file it was picked by is gone.
test.each(
  (["save", "discard"] as const).flatMap((what) => [
    { what, when: "before the folder is accepted" },
    { what, when: "once it is" },
  ]),
)("what was asked $when, with another change by then, has the key there is: $what", async ({ what, when }) => {
  const { end } = becomesAFolderWhenLetGo();
  setKey("map", "h");
  const then = waiting();
  const saving = store().save();
  await pass(0);
  if (when !== "once it is") store().leave(then);
  store().answerFolder(true);
  await pass(0);
  if (when === "once it is") store().leave(then);
  setKey("build", "j");
  end();
  await saving;
  await pass(CHECK_MS);
  expect(then, "there are changes to ask about").not.toHaveBeenCalled();
  expect(store()).toMatchObject({ asking: true, askingFolder: null, dirty: true, saving: false, editor: { key: "mine/" } });

  await store().answer(what);
  await pass(CHECK_MS);

  expect(then).toHaveBeenCalledTimes(1);
  expect(then).toHaveReturnedWith(["mine/", "other.yaml"]);
  expect(store()).toMatchObject({ asking: false, dirty: false });
  expect([keysOf("map"), keysOf("build")]).toEqual([["h"], what === "save" ? ["j"] : ["b"]]);

  // The next one was asked by its new name already, or by the old one of a template that is not there: each as it is.
  then.mockClear();
  setKey("map", "k");
  store().leave(then);
  await store().answer("discard");
  expect(then).toHaveReturnedWith(["editor.yaml", "other.yaml"]);
});

test("staying lets what waited go, also once the template is a folder", async () => {
  const { end } = becomesAFolderWhenLetGo();
  setKey("map", "h");
  const then = waiting();
  const saving = store().save();
  await pass(0);
  store().leave(then);
  store().answerFolder(true);
  await pass(0);
  setKey("build", "j");
  end();
  await saving;
  await store().answer("stay");
  await store().save();
  await pass(CHECK_MS);
  expect(then).not.toHaveBeenCalled();
  expect(store()).toMatchObject({ asking: false, dirty: false, editor: { key: "mine/" } });
});

// The key changed because it was saved, and not because it is gone: what waits puts another template on the panel, or
// closes the window, and has to find this one open as it is by then.
test("what waits for the folder goes on once the template is open again", async () => {
  const { end, order } = becomesAFolderWhenLetGo();
  setKey("map", "h");
  const then = vi.fn(() => {
    order.push("then");
    const { editor, dirty, saving, asking } = store();
    expect({ key: editor?.key, dirty, saving, asking }).toEqual({ key: "mine/", dirty: false, saving: false, asking: false });
  });
  const saving = store().save();
  await pass(0);
  store().leave(then);
  store().answerFolder(true);
  await pass(0);
  end();
  await saving;
  expect(then).toHaveBeenCalledTimes(1);
  expect(order.filter((one) => ["open_editor", "then"].includes(one))).toEqual(["open_editor", "then"]);
});

test("what waits for the copy of one of Plinth goes on once the copy is open", async () => {
  onPanel = { ...structuredClone(EDITOR), key: "builtin:editor.yaml", own: false, copyName: "editor 2" };
  await store().open();
  let end = () => {};
  const held = new Promise<void>((resolve) => (end = resolve));
  const order: string[] = [];
  invokeMock.mockImplementation(async (cmd: string, args: unknown) => {
    if (cmd === "save_edit") await held;
    order.push(cmd);
    return backend(cmd, args);
  });
  setKey("map", "h");
  const then = vi.fn((now: (key: string) => string) => {
    order.push("then");
    // One of Plinth goes on being where it was.
    return now("builtin:editor.yaml");
  });
  const saving = store().save();
  await pass(0);
  store().leave(then);
  end();
  await saving;
  expect(then).toHaveReturnedWith("builtin:editor.yaml");
  const since = order.slice(order.indexOf("save_edit"));
  expect(since.filter((one) => ["open_editor", "then"].includes(one))).toEqual(["open_editor", "then"]);
  expect(store().editor?.key).toBe("editor 2/");
});

// Let go, what is being saved would be saved all the same, and what waited would be given the key of before.
test("while it is saved the changes are not let go", async () => {
  const { end } = becomesAFolderWhenLetGo();
  setKey("map", "h");
  const then = waiting();
  const saving = store().save();
  await pass(0);
  store().answerFolder(true);
  await pass(0);
  store().leave(then);
  await store().answer("discard");
  expect(then).not.toHaveBeenCalled();
  expect(store()).toMatchObject({ asking: true, dirty: true, saving: true });
  end();
  await saving;
  expect(then).toHaveReturnedWith(["mine/", "other.yaml"]);
  expect(keysOf("map")).toEqual(["h"]);
});
