import { invoke } from "@tauri-apps/api/core";
import { beforeEach, describe, expect, test, vi } from "vitest";

import { checkEdit, type Editor, type EditPlace, type EditProblem, type EditTemplate, lookEdit, type Picture, pickPicture, saveEdit } from "../adapters/panelApi";
import backgroundFixture from "../testing/fixtures/backgrounds.json";
import editorFixture from "../testing/fixtures/editor.json";
import { changeButton, useEditorStore } from "./editorStore";

// What is behind the panel and its pages. What Rust answers to each draft is in `backgrounds.json`, which
// `what_the_page_sends_of_its_backgrounds_is_answered` of crates/plinth-tauri/src/editor.rs writes.

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn(() => Promise.resolve(() => {})) }));

const invokeMock = vi.mocked(invoke);

type Asked = { name: string; backed: boolean; draft: EditTemplate; problem: EditProblem | null; becomesFolder: string | null; pictures: Record<string, string>; after: EditTemplate };
const { bare: BARE, backed: BACKED, asked: ASKED } = backgroundFixture as unknown as { bare: EditTemplate; backed: EditTemplate; asked: Asked[] };

const COMBAT: EditPlace = { kind: "page", folder: null, page: "combat" };
const MARKS: EditPlace = { kind: "page", folder: "raid", page: "marks" };
const [FIRE, WATER]: Picture[] = [
  { kind: "new", id: 1 },
  { kind: "new", id: 2 },
];
const file = (path: string): Picture => ({ kind: "file", path });

/** The template on the panel, as its file is now. */
let onPanel: Editor;

const store = () => useEditorStore.getState();
const both = () => {
  const { panelBackground, background } = store().template!;
  return { panel: panelBackground, pages: background };
};
const sentTo = (cmd: string) => invokeMock.mock.calls.filter(([one]) => one === cmd).map(([, args]) => args as { base: number; draft: EditTemplate; folder?: string | null });

async function open(template: EditTemplate): Promise<void> {
  onPanel = { ...(editorFixture as Editor), template };
  useEditorStore.setState(useEditorStore.getInitialState(), true);
  await store().open();
}

beforeEach(async () => {
  invokeMock.mockReset();
  invokeMock.mockImplementation(async (cmd: string, args?: unknown) => {
    switch (cmd) {
      case "open_editor":
        return structuredClone(onPanel);
      case "list_templates":
        return { active: { key: onPanel.key, label: onPanel.label }, user: [], builtin: [] };
      case "look_edit":
        return { panel: {}, tones: {}, buttons: [] };
      case "save_edit": {
        const { draft, folder } = structuredClone(args) as { draft: EditTemplate; folder: string | null };
        const one = ASKED.find((one) => JSON.stringify(one.draft) === JSON.stringify(draft));
        if (one === undefined) throw new Error("Rust was not asked of this draft");
        if (folder !== one.becomesFolder) throw { message: "It has to be a folder.", original: null, changed: false, becomesFolder: one.becomesFolder };
        const revision = onPanel.revision + 1;
        onPanel = { ...onPanel, revision, bases: [...onPanel.bases, revision], template: one.after };
        return { key: onPanel.key, label: onPanel.label, revision, notShown: null, still: null, pictures: one.pictures, left: null };
      }
      default:
        return null;
    }
  });
  await open(BARE);
});

/** What the window does for each draft Rust was asked of. */
const MADE: Record<string, () => void | Promise<void>> = {
  "one behind the whole panel": () => store().setBackground("panel", FIRE),
  "one behind the pages": () => store().setBackground("pages", FIRE),
  "one behind a page": () => store().setBackground(COMBAT, FIRE),
  "one behind a page of a folder": () => store().setBackground(MARKS, FIRE),
  "two, and one of them on a button too": () => {
    store().setBackground("panel", FIRE);
    store().setBackground(COMBAT, WATER);
    store().change((template) => changeButton(template, "build", (button) => ({ ...button, look: { ...button.look, image: FIRE } })));
  },
  "another one behind the whole panel": () => store().setBackground("panel", FIRE),
  "none behind the whole panel": () => store().setBackground("panel", null),
  "none behind the pages": () => store().setBackground("pages", null),
  "a page as the template": () => store().setBackground(COMBAT, null),
  "only one, that goes behind the pages": () => {
    store().setBackground("pages", null);
    store().moveBackground("pages");
  },
  "a page less": () => store().removePage(COMBAT),
  "a folder less": () => store().removeFolder("raid"),
};

test("every draft Rust was asked of is made here", () => {
  expect(ASKED.map(({ name }) => name).sort()).toEqual(Object.keys(MADE).sort());
  expect(BACKED).toMatchObject({ panelBackground: file("images/mist.svg"), background: file("images/stone.svg") });
});

describe.each(ASKED.map((one) => [one.name, one] as const))("%s", (name, { backed, draft: wanted, becomesFolder }) => {
  beforeEach(() => open(backed ? BACKED : BARE));

  test("the draft is the one Rust was asked of, in each of the three", async () => {
    await MADE[name]();
    const draft = store().template!;
    expect(draft).toEqual(wanted);
    invokeMock.mockClear();
    await lookEdit("mine.yaml", 3, 2, draft);
    await checkEdit("mine.yaml", 3, 2, draft);
    await saveEdit("mine.yaml", 3, 2, draft, false, becomesFolder);
    const sent = invokeMock.mock.calls.map(([cmd, args]) => [cmd, JSON.stringify((args as { draft: EditTemplate }).draft)]);
    // As text, which is what crosses: with each field in its place.
    expect(sent).toEqual(["look_edit", "check_edit", "save_edit"].map((cmd) => [cmd, JSON.stringify(wanted)]));
  });

  test("once it is saved nothing is left to save, and it is undone and done again", async () => {
    await MADE[name]();
    expect(store().dirty).toBe(true);
    const saving = store().save();
    if (becomesFolder !== null) {
      await vi.waitFor(() => expect(store().askingFolder).toBe(becomesFolder));
      store().answerFolder(true);
    }
    await saving;
    expect(store().error).toBeNull();
    expect(store().dirty).toBe(false);
    expect(JSON.stringify(store().template), "no picture is new any more").not.toContain('"new"');
    while (store().canUndo) store().undo();
    expect(store().template).toEqual(backed ? BACKED : BARE);
    expect(store().dirty).toBe(true);
    while (store().canRedo) store().redo();
    expect(store().dirty).toBe(false);
  });
});

test("a picture behind the panel is asked for as one", async () => {
  invokeMock.mockClear();
  await pickPicture("background");
  expect(invokeMock.mock.calls).toEqual([["pick_picture", { use: "background" }]]);
});

test("moving the only one is one step, there and back", () => {
  store().setBackground("panel", FIRE);
  store().moveBackground("pages");
  expect(both()).toEqual({ panel: null, pages: FIRE });
  store().moveBackground("panel");
  expect(both()).toEqual({ panel: FIRE, pages: null });
  store().undo();
  expect(both()).toEqual({ panel: null, pages: FIRE });
  store().undo();
  expect(both()).toEqual({ panel: FIRE, pages: null });
  store().undo();
  expect(both()).toEqual({ panel: null, pages: null });
  expect(store()).toMatchObject({ canUndo: false, dirty: false });
});

test("where it is already, and without any, moving it is no change", () => {
  for (const to of ["panel", "pages"] as const) store().moveBackground(to);
  expect(store().canUndo).toBe(false);
  store().setBackground("pages", FIRE);
  store().moveBackground("pages");
  store().undo();
  expect(store().canUndo, "only one was made").toBe(false);
});

test("with the two none is moved over the other", async () => {
  await open(BACKED);
  for (const to of ["panel", "pages"] as const) store().moveBackground(to);
  expect(both()).toEqual({ panel: BACKED.panelBackground, pages: BACKED.background });
  expect(store()).toMatchObject({ canUndo: false, dirty: false });
});

test("each one changes alone, and those of the pages stay", async () => {
  await open(BACKED);
  store().setBackground("pages", FIRE);
  expect(store().template).toEqual({ ...BACKED, background: FIRE });
  store().setBackground("panel", null);
  expect(store().template).toEqual({ ...BACKED, background: FIRE, panelBackground: null });
  store().moveBackground("panel");
  expect(store().template).toEqual({ ...BACKED, background: null, panelBackground: FIRE });
  // What two pages called the same have is told by their folder.
  store().setBackground(MARKS, WATER);
  expect(store().template?.pages.map(({ background }) => background)).toEqual([null, file("images/glow.svg"), WATER]);
  // A page there is not, and the sidebar, have none.
  const before = store().template;
  store().setBackground({ kind: "page", folder: null, page: "marks" }, FIRE);
  store().setBackground({ kind: "sidebar" }, FIRE);
  expect(store().template).toEqual(before);
});

test("the one it has already is no change", async () => {
  await open(BACKED);
  store().setBackground("panel", file("images/mist.svg"));
  store().setBackground(COMBAT, file("images/glow.svg"));
  expect(store()).toMatchObject({ canUndo: false, dirty: false });
  // There and back is none either.
  store().setBackground(COMBAT, null);
  store().setBackground(COMBAT, file("images/glow.svg"));
  expect(store().dirty).toBe(false);
});

test("discarding brings them all back, and the page in sight stays", async () => {
  await open(BACKED);
  store().showPage("/combat");
  store().showPane("pages");
  for (const of of ["panel", "pages", COMBAT, MARKS] as const) store().setBackground(of, null);
  expect([store().page, store().pane]).toEqual(["/combat", "pages"]);
  store().discard();
  expect(store().template).toEqual(BACKED);
  expect(store().dirty).toBe(false);
});

test("a new page has none of its own, and saying no to the folder keeps what was put", async () => {
  store().addPage(null, { back: "Back" });
  expect(store().template?.pages.map(({ background }) => background)).toEqual([null, null, null, null]);
  store().undo();
  store().setBackground("panel", FIRE);
  const saving = store().save();
  await vi.waitFor(() => expect(store().askingFolder).toBe("mine"));
  store().answerFolder(false);
  await saving;
  expect(both().panel).toEqual(FIRE);
  expect(store()).toMatchObject({ dirty: true, canUndo: true, error: null });
  expect(sentTo("save_edit").map(({ folder }) => folder)).toEqual([null]);
});
