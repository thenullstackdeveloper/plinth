import { invoke } from "@tauri-apps/api/core";
import { afterEach, beforeEach, expect, test, vi } from "vitest";

import type { EditButton, EditPlace, EditProblem, Editor, EditTemplate, NotSaved, Picture } from "../adapters/panelApi";
import { NO_LOOK, pictureKey } from "../look";
import answers from "../testing/fixtures/page-edits.json";
import editorFixture from "../testing/fixtures/editor.json";
import { asSeen, changeButton, pageTabs, placeKey, useEditorStore } from "./editorStore";

// What is done to the pages of a draft. What Rust answers to each draft is in `page-edits.json`, which
// `what_the_page_sends_of_its_pages_is_answered` of crates/plinth-tauri/src/editor.rs writes.

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn(() => Promise.resolve(() => {})) }));

const invokeMock = vi.mocked(invoke);

const CHECK_MS = 150;
const EDITOR = editorFixture as Editor;
const WORDS = { back: "Back" };

const at = (page: string, folder: string | null = null): EditPlace => ({ kind: "page", folder, page });

type Answer = { name: string; draft: EditTemplate; problem: EditProblem | null; after: EditTemplate | null };
const ANSWERS = answers as Answer[];
const answerOf = (name: string): Answer => {
  const answer = ANSWERS.find((one) => one.name === name);
  if (answer === undefined) throw new Error(`Rust says nothing of ${name}`);
  return answer;
};

type Sent = { key: string | null; revision: number; base: number; draft: EditTemplate; asCopy?: boolean; folder?: string | null };

/** The template on the panel, as its file is now. */
let onPanel: Editor;
/** What `check_edit` answers to a draft; what Rust did, to one of those it was asked. */
let check: (draft: EditTemplate) => EditProblem | null;
/** The name of the folder that a template of a single file has to be to have pictures. */
let becomes: string | null;

const isSame = (a: unknown, b: unknown) => JSON.stringify(a) === JSON.stringify(b);
/** With the fields in one order: Rust writes them in its own. */
const inOneOrder = (value: unknown): unknown =>
  Array.isArray(value)
    ? value.map(inOneOrder)
    : typeof value === "object" && value !== null
      ? Object.fromEntries(Object.entries(value).sort(([a], [b]) => (a < b ? -1 : 1)).map(([name, one]) => [name, inOneOrder(one)]))
      : value;
const known = (draft: EditTemplate) => ANSWERS.find((one) => isSame(inOneOrder(one.draft), inOneOrder(draft)));

/** The template of `draft` as Rust reads it again: a page that is new, or of another size, says its own. */
function readAgain(draft: EditTemplate): EditTemplate {
  const answer = known(draft);
  if (answer?.after != null) return answer.after;
  const before = new Map(onPanel.template.pages.map((page) => [placeKey(page.place), page]));
  return {
    ...draft,
    pages: draft.pages.map((page) => {
      const was = before.get(placeKey(page.place));
      const { rows, cols } = page;
      return was !== undefined && was.rows === rows && was.cols === cols ? page : { ...page, minRows: rows, minCols: cols };
    }),
    buttons: draft.buttons.map((button) => ({ ...button, copyOf: null })),
  };
}

/** `draft` with each new picture as the file it is now. */
function withFiles(draft: EditTemplate): { draft: EditTemplate; pictures: Record<string, string> } {
  const pictures: Record<string, string> = {};
  const one = (picture: Picture | null): Picture | null => {
    if (picture?.kind !== "new") return picture;
    pictures[picture.id] = `images/fire-${picture.id}.png`;
    return { kind: "file", path: pictures[picture.id] };
  };
  const buttons = draft.buttons.map((button) => ({ ...button, look: { ...button.look, image: one(button.look.image) } }));
  return { draft: { ...draft, buttons }, pictures };
}

async function backend(cmd: string, args: unknown): Promise<unknown> {
  switch (cmd) {
    case "open_editor":
      return structuredClone(onPanel);
    case "list_templates":
      return { active: { key: onPanel.key, label: onPanel.label }, user: [], builtin: [] };
    case "check_edit":
      return check(structuredClone(args as Sent).draft);
    case "save_edit": {
      const { key, revision, draft: sent, folder } = structuredClone(args) as Sent;
      const { draft, pictures } = withFiles(sent);
      const isNewFolder = becomes !== null && key?.endsWith("/") === false && Object.keys(pictures).length > 0;
      if (isNewFolder && folder !== becomes) {
        throw { message: "It has to be a folder.", original: null, changed: false, becomesFolder: becomes } satisfies NotSaved;
      }
      const now = revision + 1;
      onPanel = {
        ...onPanel,
        ...(isNewFolder && { key: `${becomes}/` }),
        revision: now,
        bases: [...onPanel.bases, now],
        template: readAgain(draft),
      };
      return { key: onPanel.key, label: onPanel.label, revision: now, notShown: null, still: null, pictures, left: null };
    }
    case "editor_unsaved":
      return null;
    default:
      throw new Error(`unexpected command ${cmd}`);
  }
}

const store = () => useEditorStore.getState();
const pass = (ms: number) => vi.advanceTimersByTimeAsync(ms);
const draft = (): EditTemplate => {
  const { template } = store();
  if (template === null) throw new Error("nothing is open");
  return template;
};
const pages = (template = draft()) => template.pages.map(({ place }) => placeKey(place));
const ids = (template = draft()) => template.buttons.map(({ id }) => id);
const pageOf = (key: string) => draft().pages.find(({ place }) => placeKey(place) === key);
const buttonOf = (id: string): EditButton | undefined => draft().buttons.find((one) => one.id === id);
const tabs = () => pageTabs(draft()).map(({ name }) => name);

const sent = (cmd: "save_edit" | "check_edit"): Sent[] =>
  invokeMock.mock.calls.filter(([name]) => name === cmd).map(([, args]) => structuredClone(args) as Sent);

/** What is seen of the draft: the page and the button chosen are there. */
const expectShown = (key: string) => {
  expect(store().page).toBe(key);
  expect(pages()).toContain(key);
  const { chosen } = store();
  if (chosen !== null) expect(ids()).toContain(chosen);
};

async function start(editor: Editor): Promise<void> {
  onPanel = structuredClone(editor);
  useEditorStore.setState(useEditorStore.getInitialState(), true);
  await store().open();
  await pass(CHECK_MS);
  invokeMock.mockClear();
}

const withTemplate = (its: Partial<EditTemplate>): Editor => ({ ...EDITOR, template: { ...EDITOR.template, ...its } });

beforeEach(async () => {
  vi.useFakeTimers();
  check = (one) => known(one)?.problem ?? null;
  becomes = null;
  invokeMock.mockReset();
  invokeMock.mockImplementation(backend);
  await start(EDITOR);
});

afterEach(() => {
  vi.clearAllTimers();
  vi.useRealTimers();
});

const MENUS = at("menus");
const COMBAT = at("combat");
const NEW = at("page_1");

/** Puts in the page `place` a button as finished as the ones Rust was asked about. */
const fill = (place: EditPlace, id = "button_1") =>
  store().change((template) => ({
    ...template,
    buttons: [
      ...template.buttons,
      {
        id,
        place,
        row: 0,
        col: 0,
        rowSpan: 1,
        colSpan: 1,
        label: "Fishing",
        labelLanguage: null,
        tap: { kind: "keys", keys: ["n"] },
        longPress: null,
        doubleTap: null,
        faces: [],
        shows: false,
        look: NO_LOOK,
        copyOf: null,
        keysLanguage: null,
        changesEveryLanguage: false,
        onPanel: { kind: "shown" },
      },
    ],
  }));

// Each thing is done here as the window does it, and what is sent is what Rust was asked.
for (const { name, act } of [
  { name: "a page more", act: () => store().addPage(null, WORDS) },
  {
    name: "a page more with a button",
    act: () => {
      store().addPage(null, WORDS);
      fill(NEW);
    },
  },
  {
    name: "a page more in a folder",
    act: () => {
      store().showPage("raid/marks");
      store().addPage("raid", WORDS);
    },
  },
  { name: "a page less", act: () => store().removePage(COMBAT) },
  { name: "a page and its folder less", act: () => store().removePage(MENUS) },
  { name: "a page put first", act: () => store().movePage(COMBAT, -1) },
  { name: "a page with another name", act: () => store().renamePage(COMBAT, "Fights") },
  { name: "a page without a name", act: () => store().renamePage(COMBAT, "") },
  { name: "a folder more", act: () => store().addFolder(WORDS) },
  {
    name: "a folder more with a name",
    act: () => {
      store().addFolder(WORDS);
      store().renameFolder("folder_1", "Spells");
    },
  },
  {
    name: "a folder more that stays open",
    act: () => {
      store().addFolder(WORDS);
      store().renameFolder("folder_1", "Spells");
      store().setAfterPress("folder_1", "stay");
    },
  },
  {
    name: "a folder more inside another",
    act: () => {
      const marks = at("marks", "raid");
      store().showPage("raid/marks");
      store().resize(marks, 2, 2);
      store().addFolder(WORDS);
      store().renameFolder("folder_1", "Spells");
    },
  },
  { name: "a folder with another name", act: () => store().renameFolder("raid", "Bosses") },
  { name: "a folder without the name it had", act: () => store().renameFolder("raid", "") },
  { name: "a folder that goes back to the start", act: () => store().setAfterPress("raid", "home") },
  { name: "a folder less", act: () => store().removeFolder("raid") },
]) {
  test(`what is sent and saved is what Rust was asked: ${name}`, async () => {
    const { draft: wanted, problem, after } = answerOf(name);
    await act();
    await pass(CHECK_MS);
    expect(draft()).toEqual(wanted);
    expect(sent("check_edit").at(-1)).toEqual({ key: "editor.yaml", revision: 1, base: 1, draft: wanted });
    expect(store().problem).toEqual(problem);

    await store().save();
    if (problem !== null) {
      expect(sent("save_edit"), "with a problem it is not saved").toEqual([]);
      return;
    }
    expect(sent("save_edit")).toEqual([{ key: "editor.yaml", revision: 1, base: 1, draft: wanted, asCopy: false, folder: null }]);
    expect(store().template).toEqual(after);
    expect(store()).toMatchObject({ dirty: false, canUndo: true, problem: null });

    // What Rust reads again says a little more than the draft, and it is no change.
    let steps = 0;
    for (; store().canUndo; steps += 1) store().undo();
    expect(draft()).toEqual(EDITOR.template);
    expect(store().dirty).toBe(true);
    for (; steps > 0; steps -= 1) store().redo();
    expect(store(), "done again it is as it was saved").toMatchObject({ dirty: false, canRedo: false });
  });
}

test("a new page is one step, is shown with the pages beside it, and goes back to the one there was", () => {
  store().choose("build");
  store().addPage(null, WORDS);
  expect(store()).toMatchObject({ page: "/page_1", pane: "pages", chosen: null, dirty: true, canUndo: true });
  expect(tabs()).toEqual(["Menus", "Combat", "3", "Raid › Marks"]);
  store().undo();
  expect(store()).toMatchObject({ page: "/menus", chosen: "build", dirty: false, canUndo: false });
  expect(draft()).toEqual(EDITOR.template);
  store().redo();
  expectShown("/page_1");
});

test("a new page is as large as the one shown", () => {
  for (const [shown, rows, cols] of [["/combat", 1, 1], ["raid/marks", 1, 2], ["/menus", 2, 3]] as const) {
    store().showPage(shown);
    store().addPage(null, WORDS);
    expect(pageOf(store().page), shown).toMatchObject({ name: null, rows, cols, minRows: 0, minCols: 0 });
  }
  // As it is in the draft, and not as it was saved.
  store().showPage("/menus");
  store().resize(MENUS, 4, 5);
  store().addPage(null, WORDS);
  expect(pageOf(store().page)).toMatchObject({ rows: 4, cols: 5 });
});

test("in a folder a page has its way back, called as the window says", () => {
  store().showPage("/menus");
  store().addPage("raid", { back: "Atrás" });
  expect(pages()).toEqual(["/menus", "/combat", "raid/marks", "raid/page_1"]);
  const inIt = draft().buttons.filter(({ place }) => placeKey(place) === "raid/page_1");
  expect(inIt).toEqual([expect.objectContaining({ label: "Atrás", tap: { kind: "app", action: "app.back" }, row: 0, col: 0 })]);
  // Another one has another button.
  store().addPage("raid", { back: "Atrás" });
  expect(new Set(ids()).size).toBe(ids().length);
  // It is all one step.
  store().undo();
  store().undo();
  expect(draft()).toEqual(EDITOR.template);
});

test("a page goes with all that leads to it in one step, once Rust says it can", async () => {
  const goTo = { kind: "app" as const, action: "app.go_to_page:combat" };
  const buttons = EDITOR.template.buttons.map((one) =>
    one.id === "map" ? { ...one, tap: goTo } : one.id === "build" ? { ...one, longPress: goTo } : one,
  );
  const editor = withTemplate({ buttons });
  await start(editor);
  store().showPage("/combat");
  store().choose("attack");
  store().showPane("pages");
  invokeMock.mockClear();
  await store().removePage(COMBAT);
  const [asked] = sent("check_edit");
  expect(ids(asked.draft)).not.toContain("map");
  expect(pages()).toEqual(["/menus", "raid/marks"]);
  expect(ids()).toEqual(ids(EDITOR.template).filter((id) => id !== "map" && id !== "attack"));
  expect(buttonOf("build")).toMatchObject({ longPress: null });
  expectShown("/menus");
  expect(store()).toMatchObject({ pane: "pages", canUndo: true });
  store().undo();
  expect(draft()).toEqual(editor.template);
  expect(store()).toMatchObject({ canUndo: false, dirty: false, chosen: "attack", page: "/combat" });
});

test("the page shown stays while another one goes, and else it is one of its folder", async () => {
  store().showPage("/menus");
  await store().removePage(COMBAT);
  expectShown("/menus");
  store().undo();
  // Two pages more in the folder: the one that goes is in the middle.
  for (let n = 0; n < 2; n += 1) store().addPage("raid", WORDS);
  store().showPage("raid/page_1");
  await store().removePage(at("page_1", "raid"));
  expect(store().page).toMatch(/^raid\/(marks|page_2)$/);
  expectShown(store().page);
  // And the last one.
  store().showPage("raid/page_2");
  await store().removePage(at("page_2", "raid"));
  expectShown("raid/marks");
});

test("what cannot go stays as it is, and it is said", async () => {
  const why: EditProblem = {
    reason: "no-way-out",
    message: "There would be no way back from the folder `Raid`.",
    original: null,
    button: null,
    face: null,
    gesture: null,
    step: null,
    place: null,
    folder: null,
  };
  check = (one) => (pages(one).includes("/combat") ? null : why);
  store().showPage("/combat");
  await store().removePage(COMBAT);
  expect(draft()).toEqual(EDITOR.template);
  expect(store()).toMatchObject({ refused: { message: why.message }, dirty: false, canUndo: false, page: "/combat" });
  // Until something else is done.
  store().renamePage(COMBAT, "Fights");
  expect(store().refused).toBeNull();
});

test("the only page of the template or of a folder is not taken away, and nothing is asked", async () => {
  await store().removePage(at("marks", "raid"));
  expect(draft()).toEqual(EDITOR.template);
  await start(withTemplate({ pages: [EDITOR.template.pages[1]], folders: [], buttons: EDITOR.template.buttons.filter(({ id }) => id === "attack") }));
  await store().removePage(COMBAT);
  expect(pages()).toEqual(["/combat"]);
  expect(sent("check_edit")).toEqual([]);
  expect(store()).toMatchObject({ canUndo: false, dirty: false });
});

test("a page that is changed while its removal is asked about is not lost", async () => {
  let answer: () => void = () => {};
  invokeMock.mockImplementation((cmd, args) =>
    cmd === "check_edit" ? new Promise((done) => (answer = () => done(null))) : backend(cmd, args),
  );
  const removing = store().removePage(COMBAT);
  store().renamePage(COMBAT, "Fights");
  await pass(0);
  answer();
  await removing;
  expect(pageOf("/combat")?.name).toBe("Fights");
});

test("a page goes up and down among those of its place, and no further", () => {
  store().addPage("raid", WORDS);
  store().addPage(null, WORDS);
  const all = ["/menus", "/combat", "/page_2", "raid/marks", "raid/page_1"];
  expect([...pages()].sort()).toEqual([...all].sort());
  const order = (folder: string) => pages().filter((key) => key.startsWith(folder));
  const steps = () => {
    let many = 0;
    for (; store().canUndo; many += 1) store().undo();
    for (let n = 0; n < many; n += 1) store().redo();
    return many;
  };
  const before = steps();
  store().movePage(MENUS, -1);
  store().movePage(at("page_1", "raid"), 1);
  expect(steps(), "at the ends nothing happens").toBe(before);
  store().movePage(MENUS, 1);
  expect(order("/")[0]).toBe("/combat");
  expect(order("raid/")).toEqual(["raid/marks", "raid/page_1"]);
  store().movePage(at("page_1", "raid"), -1);
  expect(order("raid/")).toEqual(["raid/page_1", "raid/marks"]);
  expect(steps(), "each one is a step").toBe(before + 2);
  // What is on them goes with them, and the page shown is the same one.
  expect([...ids()].sort()).toEqual([...ids(EDITOR.template), "button_1"].sort());
});

test("the page shown stays shown when it is moved", () => {
  store().showPage("/combat");
  store().movePage(COMBAT, -1);
  expectShown("/combat");
  expect(tabs()).toEqual(["Combat", "Menus", "Raid › Marks"]);
});

test("the letters of a name are undone at once, and those of another page apart", () => {
  for (const name of ["F", "Fi", "Fig"]) store().renamePage(COMBAT, name);
  for (const name of ["M", "Ma"]) store().renamePage(MENUS, name);
  expect(tabs()).toEqual(["Ma", "Fig", "Raid › Marks"]);
  store().undo();
  expect(tabs()).toEqual(["Menus", "Fig", "Raid › Marks"]);
  store().undo();
  expect(store()).toMatchObject({ dirty: false, canUndo: false });
  // The one of a folder can be called as one of the root, and is another one.
  store().renamePage(at("marks", "raid"), "Menus");
  expect(tabs()).toEqual(["Menus", "Combat", "Raid › Menus"]);
});

test("a page without a name has none, and not one with nothing in it", () => {
  for (const name of ["", "   "]) {
    store().renamePage(COMBAT, name);
    expect(pageOf("/combat")?.name).toBeNull();
    store().undo();
  }
  // Spaces inside or at the end stay while it is written.
  store().renamePage(COMBAT, "Big ");
  expect(pageOf("/combat")?.name).toBe("Big ");
});

test("choosing a button goes back to its card, and showing a page does not", () => {
  expect(store().pane).toBe("button");
  store().showPane("pages");
  store().showPage("/combat");
  expect(store().pane).toBe("pages");
  store().choose("attack");
  expect(store().pane).toBe("button");
});

test("leaving the changes while a new page is shown shows one that is there", async () => {
  store().addPage(null, WORDS);
  store().discard();
  expect(draft()).toEqual(EDITOR.template);
  expect(pages()).toContain(store().page);
  store().undo();
  expectShown("/page_1");
});

test("a page undone after it was saved is made of the text that had it, with its pictures and its states", async () => {
  // All that a draft does not say of a button is in that text.
  const dressed = EDITOR.template.buttons.map((one) =>
    one.id === "attack"
      ? {
          ...one,
          shows: true,
          faces: [{ value: "on", label: "On", labelLanguage: null, tap: null, look: { ...NO_LOOK, tone: "danger" } }],
          look: { ...one.look, image: { kind: "file" as const, path: "img/sword.png" } },
        }
      : one,
  );
  const images = { ...EDITOR.images, "img/sword.png": { uri: "data:image/png;base64,U1dPUkQ=", mask: false } };
  const editor = { ...withTemplate({ buttons: dressed }), images };
  await start(editor);
  await store().removePage(COMBAT);
  await store().save();
  // Rust gives only the images there are.
  onPanel = { ...onPanel, images: EDITOR.images };
  await store().open();
  store().undo();
  expect(draft()).toEqual(editor.template);
  expect(store().editor?.images["img/sword.png"], "it is still drawn").toEqual(images["img/sword.png"]);
  await pass(CHECK_MS);
  await store().save();
  expect(sent("save_edit").map(({ revision, base }) => [revision, base])).toEqual([
    [1, 1],
    [2, 1],
  ]);
  expect(sent("save_edit")[1].draft).toEqual(editor.template);
  store().redo();
  expect(pages()).toEqual(["/menus", "raid/marks"]);
});

test("the same when the template is a folder since that save", async () => {
  becomes = "editor";
  const putImage = (id: string, picture: number) => {
    store().keepPicture(`new:${picture}`, { uri: `data:image/png;base64,${picture}`, mask: false });
    store().change((template) =>
      changeButton(template, id, (one) => ({ ...one, look: { ...one.look, image: { kind: "new", id: picture } } })),
    );
  };
  // One in the page that goes and is in no file yet, and one that makes it a folder.
  putImage("attack", 7);
  await store().removePage(COMBAT);
  putImage("map", 8);
  const saving = store().save();
  await pass(0);
  expect(store().askingFolder).toBe("editor");
  store().answerFolder(true);
  await saving;
  expect(store().editor?.key).toBe("editor/");
  expect(Object.keys(sent("save_edit")[1].draft.pages)).toHaveLength(2);

  store().undo();
  store().undo();
  expect(pages()).toEqual(["/menus", "/combat", "raid/marks"]);
  const image = buttonOf("attack")?.look.image ?? null;
  expect(image, "it was never saved").toEqual({ kind: "new", id: 7 });
  expect(store().pictures[pictureKey(image as Picture)]?.uri).toBe("data:image/png;base64,7");
  await pass(CHECK_MS);
  await store().save();
  expect(sent("save_edit").at(-1)).toMatchObject({ key: "editor/", revision: 2, base: 1, folder: null });
  expect(buttonOf("attack")?.look.image).toEqual({ kind: "file", path: "images/fire-7.png" });
  expect(store().dirty).toBe(false);
});

// --- What is saved is not left to save ---

/** `draft` as Rust reads its file: the buttons page by page, each page with the size it says, and where each folder is opened from. */
function asRustReads(draft: EditTemplate): EditTemplate {
  const { pages: was } = EDITOR.template;
  const pages = draft.pages.map((page) => {
    const old = was.find(({ place }) => placeKey(place) === placeKey(page.place));
    const isAsItWas = old !== undefined && old.rows === page.rows && old.cols === page.cols;
    return isAsItWas ? page : { ...page, minRows: page.rows, minCols: page.cols };
  });
  const places = [...pages.map(({ place }) => placeKey(place)), "sidebar"];
  return {
    ...draft,
    pages,
    folders: draft.folders.map((folder) => ({ ...folder, parent: "raid" })),
    buttons: places.flatMap((key) => draft.buttons.filter(({ place }) => placeKey(place) === key)).map((one) => ({ ...one, copyOf: null })),
  };
}

test.each<[string, () => void]>([
  ["a new button", () => store().add(MENUS, 1, 1)],
  ["another size of a page", () => store().resize(MENUS, 4, 5)],
  ["a new page", () => store().addPage(null, WORDS)],
])("saved, undone and done again there is nothing to save: %s", async (_, act) => {
  invokeMock.mockImplementation(async (cmd, args) => {
    const answer = await backend(cmd, args);
    if (cmd === "save_edit") onPanel = { ...onPanel, template: asRustReads((structuredClone(args) as Sent).draft) };
    return answer;
  });
  act();
  const made = structuredClone(draft());
  await store().save();
  const read = structuredClone(draft());
  expect(read, "Rust says it in another way").not.toEqual(made);
  expect(store().dirty).toBe(false);

  // Something else is saved, and it is what was saved the first time that is saved again.
  store().renamePage(COMBAT, "Fights");
  await store().save();
  store().undo();
  expect(store().dirty).toBe(true);
  await store().save();
  expect(draft()).toEqual(read);
  store().undo();
  expect(store().dirty).toBe(true);
  store().redo();
  expect(store().dirty, "as it was made, before Rust read it").toBe(false);
  // It is what is saved, and no other thing.
  store().redo();
  expect(store()).toMatchObject({ dirty: true, canRedo: false });
});

test("once saved, a new button is undone and done again as many times as wanted", async () => {
  invokeMock.mockImplementation(async (cmd, args) => {
    const answer = await backend(cmd, args);
    if (cmd === "save_edit") onPanel = { ...onPanel, template: asRustReads((structuredClone(args) as Sent).draft) };
    return answer;
  });
  store().add(MENUS, 1, 1);
  await store().save();
  for (let times = 0; times < 2; times += 1) {
    store().undo();
    expect(store()).toMatchObject({ dirty: true, canRedo: true });
    store().redo();
    expect(store()).toMatchObject({ dirty: false, canUndo: true });
  }
});

test("a folder undone after it was saved is made of the text that had it, in one step", async () => {
  store().showPage("raid/marks");
  await store().removeFolder("raid");
  expect(draft().folders).toEqual([]);
  expect(pages()).toEqual(["/menus", "/combat"]);
  expect(ids()).toEqual(["map", "build", "heal", "attack", "lock"]);
  expectShown(store().page);
  await store().save();
  expect(store()).toMatchObject({ dirty: false, canUndo: true });
  store().undo();
  expect(draft()).toEqual(EDITOR.template);
  expect(store()).toMatchObject({ dirty: true, canUndo: false, page: "raid/marks" });
  await pass(CHECK_MS);
  await store().save();
  expect(sent("save_edit").map(({ revision, base }) => [revision, base])).toEqual([
    [1, 1],
    [2, 1],
  ]);
  store().redo();
  expect(draft().folders).toEqual([]);
});

test("a folder that is new goes as it came, also once it is saved", async () => {
  store().addFolder(WORDS);
  store().renameFolder("folder_1", "Spells");
  await pass(CHECK_MS);
  await store().save();
  expect(store()).toMatchObject({ dirty: false, error: null });
  await store().removeFolder("folder_1");
  expect(draft().folders).toEqual(EDITOR.template.folders);
  expect(pages()).toEqual(pages(EDITOR.template));
  expect(ids()).toEqual(ids(EDITOR.template));
  store().undo();
  expect(draft().folders.map(({ name }) => name)).toEqual(["Raid", "Spells"]);
  expect(store().dirty).toBe(false);
});

test("a page without a name is said by its number, as its tab", async () => {
  const problem = answerOf("a page more").problem as EditProblem;
  expect(problem.message).toContain("`page_1`");
  store().addPage(null, WORDS);
  expect(asSeen(draft(), problem).message).toBe(problem.message.replace("page_1", "3"));
  store().renamePage(NEW, "$& `now`");
  expect(asSeen(draft(), problem).message, "as it is called by now").toBe(problem.message.replace("page_1", () => "$& `now`"));
  // What else can be wrong with a page does not name it.
  const long = { ...problem, reason: "template", message: "It is too long.", place: at("marks", "raid") };
  expect(asSeen(draft(), long).message).toBe("`Raid › Marks`: It is too long.");
  expect(asSeen(draft(), { ...long, place: null }).message).toBe("It is too long.");
});
