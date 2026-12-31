import { invoke } from "@tauri-apps/api/core";
import { afterEach, beforeEach, expect, test, vi } from "vitest";

import type { EditPlace, EditProblem, Editor, EditTemplate, Picture } from "../adapters/panelApi";
import { drawingOf, NO_LOOK, pictureKey } from "../look";
import editorFixture from "../testing/fixtures/editor.json";
import { type BackgroundOf, changeButton, placeKey, useEditorStore } from "./editorStore";

// What a draft does not know of a button is in the text it is made of: each draft goes with the number of its own.

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn() }));

const invokeMock = vi.mocked(invoke);

const CHECK_MS = 150;
const EDITOR = editorFixture as Editor;

type Sent = { key: string | null; revision: number; base: number; draft: EditTemplate };

/** The template the panel has, as its file is now. */
let onPanel: Editor;
/** What `check_edit` answers. */
let check: (sent: Sent) => EditProblem | null;

/** `template` with only the images its buttons have, as Rust gives them, and its copies as buttons like the others. */
function dressed(template: EditTemplate): Pick<Editor, "template" | "images"> {
  const keys = template.buttons.flatMap(({ look }) => (look.icon === null ? [] : [pictureKey(look.icon)]));
  const images = Object.fromEntries(keys.map((key) => [key, EDITOR.images[key] ?? { uri: `drawing of ${key}`, mask: true }]));
  return { images, template: { ...template, buttons: template.buttons.map((button) => ({ ...button, copyOf: null })) } };
}

/** `template` as Rust writes it: each new picture is a file of its folder. */
function withFiles(template: EditTemplate): { draft: EditTemplate; pictures: Record<string, string> } {
  const pictures: Record<string, string> = {};
  const one = (picture: Picture | null): Picture | null => {
    if (picture?.kind !== "new") return picture;
    pictures[picture.id] = `images/fire-${picture.id}.png`;
    return { kind: "file", path: pictures[picture.id] };
  };
  const buttons = template.buttons.map((button) => ({
    ...button,
    look: { ...button.look, icon: one(button.look.icon), image: one(button.look.image) },
  }));
  const pages = template.pages.map((page) => ({ ...page, background: one(page.background) }));
  const [background, panelBackground] = [one(template.background), one(template.panelBackground)];
  return { draft: { ...template, pages, buttons, background, panelBackground }, pictures };
}

async function backend(cmd: string, args: unknown): Promise<unknown> {
  switch (cmd) {
    case "open_editor":
      return structuredClone(onPanel);
    case "list_templates":
      return { active: { key: onPanel.key, label: onPanel.label } };
    case "check_edit":
      return check(structuredClone(args) as Sent);
    case "save_edit": {
      const { key, revision, draft: sent } = structuredClone(args) as Sent;
      const { draft, pictures } = withFiles(sent);
      const now = revision + 1;
      onPanel = { ...onPanel, revision: now, bases: [...onPanel.bases, now], ...dressed(draft) };
      return { key, label: onPanel.label, revision: now, notShown: null, still: null, pictures, left: null };
    }
    case "editor_unsaved":
      return null;
    default:
      throw new Error(`unexpected command ${cmd}`);
  }
}

const store = () => useEditorStore.getState();
const pass = (ms: number) => vi.advanceTimersByTimeAsync(ms);
const ids = (template = store().template) => template?.buttons.map(({ id }) => id);

/** What each save or check was sent: over which text, and made of which. */
const sent = (cmd: "save_edit" | "check_edit") =>
  invokeMock.mock.calls.filter(([name]) => name === cmd).map(([, args]) => structuredClone(args) as Sent);
const bases = (cmd: "save_edit" | "check_edit") => sent(cmd).map(({ revision, base }) => [revision, base]);

const setKey = (id: string, key: string) =>
  store().change((template) => changeButton(template, id, (button) => ({ ...button, tap: { kind: "keys", keys: [key] } })));

/** The image the button `id` is drawn with. */
const imageOf = (id: string) => {
  const { template, editor } = store();
  const look = template?.buttons.find((button) => button.id === id)?.look;
  return look && editor ? (drawingOf(editor.images, look) ?? null) : null;
};
const ICONS = Object.fromEntries(EDITOR.template.buttons.map(({ id, look }) => [id, drawingOf(EDITOR.images, look) ?? null]));

beforeEach(async () => {
  vi.useFakeTimers();
  onPanel = structuredClone(EDITOR);
  check = () => null;
  invokeMock.mockReset();
  invokeMock.mockImplementation(backend);
  useEditorStore.setState(useEditorStore.getInitialState(), true);
  await store().open();
  await pass(CHECK_MS);
  invokeMock.mockClear();
});

afterEach(() => {
  vi.clearAllTimers();
  vi.useRealTimers();
});

test("a button that comes back once it was saved is made of the text that had it", async () => {
  await store().remove("map");
  await store().save();
  store().undo();
  expect(ids()).toEqual(ids(EDITOR.template));
  await pass(CHECK_MS);
  expect(bases("check_edit").at(-1), "it is checked as it will be saved").toEqual([2, 1]);
  await store().save();

  // Done and undone again, each time over what there is, and made of the same.
  store().redo();
  expect(ids()).not.toContain("map");
  await store().save();
  store().undo();
  await store().save();
  expect(bases("save_edit")).toEqual([
    [1, 1],
    [2, 1],
    [3, 1],
    [4, 1],
  ]);
  expect(store()).toMatchObject({ dirty: false, base: 5 });
});

test("what is changed once it is back goes with it", async () => {
  await store().remove("map");
  await store().save();
  store().undo();
  setKey("map", "h");
  await store().move("map", { place: { kind: "page", folder: null, page: "menus" }, row: 0, col: 2 });
  expect(bases("check_edit").at(-1), "so is whether it can be moved").toEqual([2, 1]);
  await store().save();
  expect(bases("save_edit")).toEqual([
    [1, 1],
    [2, 1],
  ]);
  // From then on, of what was saved.
  setKey("map", "j");
  await store().save();
  expect(bases("save_edit").at(-1)).toEqual([3, 3]);
});

test("with other changes saved in between, each is made of its own", async () => {
  await store().remove("map");
  await store().save();
  setKey("build", "h");
  await store().save();
  await store().remove("heal");
  await store().save();
  for (let time = 0; time < 3; time += 1) {
    store().undo();
    await store().save();
  }
  expect(bases("save_edit").slice(3)).toEqual([
    [4, 3],
    [5, 2],
    [6, 1],
  ]);
  expect(ids()).toEqual(ids(EDITOR.template));
});

test("discarding goes back to the text there is, and undoing it to the one it was", async () => {
  await store().remove("map");
  await store().save();
  store().undo();
  expect(store().base).toBe(1);
  store().discard();
  expect(store()).toMatchObject({ dirty: false, base: 2 });
  expect(ids()).not.toContain("map");

  store().undo();
  expect(store()).toMatchObject({ dirty: true, base: 1 });
  expect(ids()).toContain("map");
  store().redo();
  expect(store()).toMatchObject({ dirty: false, base: 2 });
  setKey("build", "h");
  await store().save();
  expect(bases("save_edit").at(-1)).toEqual([2, 2]);
});

test("a file somebody else changed has nothing to undo, though it looks the same", async () => {
  setKey("map", "h");
  await store().save();
  expect(store().canUndo).toBe(true);
  // A colour, which the window does not show.
  onPanel = { ...onPanel, revision: 9, bases: [9] };
  await store().open();
  expect(store()).toMatchObject({ canUndo: false, base: 9 });
});

// The images went by their place in a list, which changed as buttons came and went. They go by their name now: what
// is checked is that the drawing of one that comes back is still there.
test("each button keeps its icon while they come and go", async () => {
  const drawn = () => Object.fromEntries((ids() ?? []).map((id) => [id, imageOf(id)]));
  const { map, ...others } = ICONS;
  expect(map).not.toBeNull();
  await store().remove("map");
  await store().save();
  expect(drawn()).toEqual(others);
  store().undo();
  expect(drawn()).toEqual(ICONS);
  store().redo();
  expect(drawn()).toEqual(others);
  expect(store().dirty, "it is as it was saved").toBe(false);
});

/** Adds one of the ids the editor gives, dressed by hand in its file, to the template on the panel. */
async function withButton1() {
  const map = EDITOR.template.buttons.find(({ id }) => id === "map");
  if (map === undefined) throw new Error("no map");
  const buttons = [...EDITOR.template.buttons, { ...map, id: "button_1", row: 3, col: 3, look: { ...map.look, tone: "info" } }];
  onPanel = { ...onPanel, template: { ...EDITOR.template, buttons }, revision: 20, bases: [20] };
  await store().open();
  return map.place;
}

// With its id it would be that one changed, and take its icon, its colours and its states.
test("a new button never takes the id of one its text still has", async () => {
  const place = await withButton1();
  await store().remove("button_1");
  setKey("build", "h");
  await store().save();
  // One step back it is still gone, in a draft made of the text that has it.
  store().undo();
  expect(store().base).toBe(20);
  expect(ids()).not.toContain("button_1");
  store().add(place, 3, 3);
  expect(store().chosen).toBe("button_2");
});

test("nor of one that was taken away again, by hand or with Redo", async () => {
  const place = await withButton1();
  await store().remove("button_1");
  await store().save();
  store().undo();
  store().redo();
  expect(store().base).toBe(20);
  store().add(place, 3, 3);
  expect(store().chosen).toBe("button_2");
  store().undo();
  store().undo();
  await store().remove("button_1");
  store().add(place, 3, 3);
  expect(store().chosen).toBe("button_2");
});

// It was about two places of the same drawing, made one when they were read. By their name they are two all the while.
test("two images that are the same do not make it look changed", async () => {
  const twins = structuredClone(onPanel);
  const image = { uri: "data:image/png;base64,AA==", mask: false };
  const [one, other] = twins.template.buttons;
  for (const [button, path] of [[one, "img/a.png"], [other, "img/b.png"]] as const) {
    button.look.icon = { kind: "file", path };
    twins.images[path] = { ...image };
  }
  onPanel = { ...twins, revision: 30, bases: [30] };
  await store().open();
  setKey("map", "h");
  store().undo();
  expect(store()).toMatchObject({ dirty: false, canRedo: true });
  // Read again, as when something else changes in the settings.
  await store().open();
  expect(store()).toMatchObject({ dirty: false, canRedo: true });
});

/** Puts in the draft a copy of the button `of`, as the window makes it. */
const copyButton = (of: string, id: string) =>
  store().change((template) => {
    const first = template.buttons.find((button) => button.id === of);
    if (first === undefined) throw new Error(`no ${of}`);
    return { ...template, buttons: [...template.buttons, { ...first, id, row: 1, col: 1, copyOf: first.copyOf ?? of }] };
  });

// The draft says what a copy is of, and what is saved does not: it is a button like the others by then.
test("a_copy_saved_undone_and_redone_has_nothing_to_save", async () => {
  copyButton("map", "button_1");
  expect(store().dirty).toBe(true);
  await pass(CHECK_MS);
  expect(sent("check_edit").at(-1)?.draft.buttons.at(-1)).toMatchObject({ id: "button_1", copyOf: "map" });
  await store().save();
  expect(sent("save_edit")[0].draft.buttons.at(-1)).toMatchObject({ id: "button_1", copyOf: "map" });
  expect(store(), "it was just saved").toMatchObject({ dirty: false, canUndo: true });
  store().undo();
  expect(ids()).not.toContain("button_1");
  expect(store()).toMatchObject({ dirty: true, base: 1 });
  store().redo();
  expect(ids()).toContain("button_1");
  expect(store(), "it is as it was saved").toMatchObject({ dirty: false, canUndo: true, canRedo: false });
  // Another change of the copy is one, and saving it leaves nothing again.
  setKey("button_1", "h");
  expect(store().dirty).toBe(true);
  await store().save();
  expect(store().dirty).toBe(false);
});

const SWORDS: Picture = { kind: "named", name: "lucide:swords" };
const DRAWN = { uri: "data:image/svg+xml;base64,PHN2Zy8+", mask: true };

test("the drawing of what was just chosen is kept, also after it is undone and redone", async () => {
  store().keepPicture("lucide:swords", DRAWN);
  store().change((template) =>
    changeButton(template, "map", (button) => ({ ...button, look: { ...button.look, icon: SWORDS } })),
  );
  expect(store().pictures).toEqual({ "lucide:swords": DRAWN });
  expect(store().dirty).toBe(true);
  store().undo();
  expect(store().dirty).toBe(false);
  store().redo();
  await store().save();
  expect(store()).toMatchObject({ dirty: false, pictures: { "lucide:swords": DRAWN } });
  expect(imageOf("map"), "and Rust has it by then").not.toBeNull();
});

test("without the text that had it, it says so and nothing is saved", async () => {
  await store().remove("map");
  await store().save();
  const gone: EditProblem = {
    message: "Plinth no longer has it.",
    original: null,
    reason: "original-gone",
    button: null,
    face: null,
    gesture: null,
    step: null,
    place: null,
    folder: null,
  };
  check = ({ revision, base }) => (base === revision ? null : gone);
  store().undo();
  await pass(CHECK_MS);
  expect(store().problem).toEqual(gone);
  await store().save();
  expect(sent("save_edit")).toHaveLength(1);
  store().discard();
  expect(store()).toMatchObject({ dirty: false, problem: null });
});

const FIRE = { uri: "data:image/png;base64,RklSRQ==", mask: false };

/** Puts the new picture `id` as the image of `button`, as the window does once it is chosen. */
const putImage = (button: string, id: number, uri = FIRE.uri) => {
  store().keepPicture(`new:${id}`, { uri, mask: false });
  store().change((template) =>
    changeButton(template, button, (one) => ({ ...one, look: { ...one.look, image: { kind: "new", id } } })),
  );
};
const imagePut = (id: string) => store().template?.buttons.find((button) => button.id === id)?.look.image;

/** What `picture` is drawn with, from wherever it is. */
const drawnAs = (picture: Picture | null | undefined) => {
  const { pictures, editor } = store();
  return picture ? { ...editor?.images, ...pictures }[pictureKey(picture)]?.uri : undefined;
};

// Rust knows it by its number until it is saved, and by its file from then on: wherever the number is, it changes.
test("a_picture_saved_undone_and_redone_has_nothing_to_save", async () => {
  const file: Picture = { kind: "file", path: "images/fire-7.png" };
  putImage("map", 7);
  expect(imagePut("map")).toEqual({ kind: "new", id: 7 });
  await store().save();
  expect(sent("save_edit")[0].draft.buttons.find(({ id }) => id === "map")?.look.image).toEqual({ kind: "new", id: 7 });
  expect(imagePut("map")).toEqual(file);
  expect(drawnAs(file), "it goes on being drawn").toBe(FIRE.uri);
  expect(store()).toMatchObject({ dirty: false, canUndo: true });

  store().undo();
  expect(imagePut("map")).toBeNull();
  expect(store()).toMatchObject({ dirty: true, canRedo: true });
  store().redo();
  expect(imagePut("map"), "it is the file, and not its number").toEqual(file);
  expect(store(), "it is as it was saved").toMatchObject({ dirty: false, canUndo: true, canRedo: false });
  expect(drawnAs(file)).toBe(FIRE.uri);
  // Undone and saved, and done again, it is still the file.
  store().undo();
  await store().save();
  store().redo();
  await store().save();
  expect(sent("save_edit").at(-1)?.draft.buttons.find(({ id }) => id === "map")?.look.image).toEqual(file);
});

test("a picture that was put before another change is its file in every step", async () => {
  const file: Picture = { kind: "file", path: "images/fire-7.png" };
  putImage("map", 7);
  setKey("build", "h");
  await store().save();
  store().undo();
  expect(imagePut("map")).toEqual(file);
  store().redo();
  expect(store().dirty).toBe(false);
  store().undo();
  store().undo();
  expect(imagePut("map")).toBeNull();
  store().redo();
  expect(imagePut("map")).toEqual(file);
  store().discard();
  expect(imagePut("map")).toEqual(file);
  expect(store().dirty).toBe(false);
});

test("one chosen while it is being saved is still to be saved", async () => {
  putImage("map", 7);
  const saving = store().save();
  putImage("build", 8, "data:image/png;base64,V0FURVI=");
  await saving;
  expect(imagePut("map")).toEqual({ kind: "file", path: "images/fire-7.png" });
  expect(imagePut("build"), "it is not a file yet").toEqual({ kind: "new", id: 8 });
  expect(drawnAs(imagePut("build"))).toBe("data:image/png;base64,V0FURVI=");
  expect(store().dirty).toBe(true);
  await store().save();
  expect(imagePut("build")).toEqual({ kind: "file", path: "images/fire-8.png" });
  expect(store().dirty).toBe(false);
});

// The draft keeps in which language it was, to write it there if it has a name again; the file has nothing of it.
test("a name of a state that is taken away is as it was saved once it is done again", async () => {
  const face = { value: "off", label: "Cerrada" as string | null, labelLanguage: "es" as string | null, tap: null, look: NO_LOOK };
  const withFace = (template: EditTemplate, its: Partial<typeof face>) =>
    changeButton(template, "map", (button) => ({ ...button, shows: true, faces: [{ ...face, ...its }] }));
  onPanel = { ...onPanel, template: withFace(onPanel.template, {}) };
  await store().open();
  store().change((template) => withFace(template, { label: null }));
  expect(store().dirty).toBe(true);
  await store().save();
  onPanel = { ...onPanel, template: withFace(onPanel.template, { label: null, labelLanguage: null }) };
  await store().open();
  expect(store()).toMatchObject({ dirty: false, canUndo: true });
  store().undo();
  expect(store().dirty).toBe(true);
  store().redo();
  expect(store().dirty).toBe(false);
});

const COMBAT: EditPlace = { kind: "page", folder: null, page: "combat" };
const MARKS: EditPlace = { kind: "page", folder: "raid", page: "marks" };

/** What is behind `of` in the draft. */
const behind = (of: BackgroundOf): Picture | null | undefined => {
  const { template } = store();
  if (of === "panel") return template?.panelBackground;
  if (of === "pages") return template?.background;
  return template?.pages.find(({ place }) => placeKey(place) === placeKey(of))?.background;
};

test.each<[string, BackgroundOf]>([
  ["the whole panel", "panel"],
  ["the pages", "pages"],
  ["a page", COMBAT],
  ["a page of a folder", MARKS],
])("a_background_saved_undone_and_redone_has_nothing_to_save: behind %s", async (_, of) => {
  const uri = "data:image/png;base64,RklSRQ==";
  store().keepPicture("new:7", { uri, mask: false });
  store().setBackground(of, { kind: "new", id: 7 });
  expect(behind(of)).toEqual({ kind: "new", id: 7 });
  expect(store()).toMatchObject({ dirty: true, canUndo: true });
  await store().save();
  const file = { kind: "file", path: "images/fire-7.png" };
  expect(behind(of)).toEqual(file);
  expect(store().dirty).toBe(false);
  expect(store().editor?.images["images/fire-7.png"]?.uri, "it goes on being drawn").toBe(uri);

  store().undo();
  expect(behind(of)).toBeNull();
  expect(store()).toMatchObject({ dirty: true, canUndo: false });
  store().redo();
  expect(behind(of), "with its file, and not the number it had").toEqual(file);
  expect(store().dirty).toBe(false);

  // Undone and saved so, and done again.
  store().undo();
  await store().save();
  expect(sent("save_edit").at(-1)).toMatchObject({ base: 1 });
  expect(store()).toMatchObject({ dirty: false });
  store().redo();
  expect(behind(of)).toEqual(file);
  await store().save();
  expect(bases("save_edit")).toEqual([
    [1, 1],
    [2, 1],
    [3, 1],
  ]);
  expect(store().dirty).toBe(false);
});

test("a page and a folder that come back have their background, once they were saved without it", async () => {
  const [glow, cave]: Picture[] = ["images/glow.png", "images/cave.png"].map((path) => ({ kind: "file", path }));
  onPanel = {
    ...onPanel,
    template: { ...onPanel.template, pages: onPanel.template.pages.map((page) => ({ ...page, background: page.place.kind === "page" && page.place.folder !== null ? cave : glow })) },
  };
  await store().open();
  const before = structuredClone(store().template);
  for (const take of [() => store().removePage(COMBAT), () => store().removeFolder("raid")]) {
    await take();
    expect(store().template?.pages).toHaveLength(2);
    store().undo();
    expect(store().template).toEqual(before);
    store().redo();
    await store().save();
    store().undo();
    expect(store().template).toEqual(before);
    await store().save();
    expect(sent("save_edit").at(-1)?.draft.pages).toEqual(before?.pages);
  }
});

test("one chosen behind the panel while it is being saved is still to be saved", async () => {
  store().setBackground("panel", { kind: "new", id: 7 });
  const saving = store().save();
  store().setBackground("panel", { kind: "new", id: 8 });
  await saving;
  expect(behind("panel")).toEqual({ kind: "new", id: 8 });
  expect(store().dirty).toBe(true);
  store().undo();
  expect(behind("panel")).toEqual({ kind: "file", path: "images/fire-7.png" });
  expect(store().dirty).toBe(false);
});
