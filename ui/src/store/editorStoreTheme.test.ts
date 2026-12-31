import { invoke } from "@tauri-apps/api/core";
import { beforeEach, describe, expect, test, vi } from "vitest";

import { checkEdit, type Editor, type EditTemplate, type EditTheme, lookEdit, saveEdit } from "../adapters/panelApi";
import editorFixture from "../testing/fixtures/editor.json";
import themeFixture from "../testing/fixtures/editor-theme.json";
import { useEditorStore } from "./editorStore";

// The theme of a draft and the values the template has over it. What Rust answers to each one is in
// `editor-theme.json`, which `what_the_page_asks_of_the_theme_is_answered` of crates/plinth-tauri/src/editor.rs writes.

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn(() => Promise.resolve(() => {})) }));

const invokeMock = vi.mocked(invoke);

type Asked = { name: string; theme: EditTheme; after: EditTheme };
const { opened: OPENED, asked: ASKED } = themeFixture as unknown as { opened: EditTemplate; asked: Asked[] };
/** What Rust reads of a file saved with `theme`. */
const readOf = (theme: EditTheme): EditTheme => {
  const one = ASKED.find((one) => one.theme.base === (theme.base ?? "default") && one.theme.own === theme.own);
  if (one === undefined) throw new Error(`Rust was not asked of ${JSON.stringify(theme)}`);
  return one.after;
};

const EDITOR: Editor = { ...(editorFixture as Editor), template: OPENED };
/** Those of Plinth, by their names. */
const THEMES = EDITOR.themes.map(({ name }) => name);

/** The template on the panel, as its file is now. */
let onPanel: Editor;

const store = () => useEditorStore.getState();
const theme = () => store().template?.theme;
const sentTo = (cmd: string) =>
  invokeMock.mock.calls.filter(([one]) => one === cmd).map(([, args]) => args as { base: number; revision: number; draft: EditTemplate });

/** Opens the template of the tests, on `its` theme. */
async function open(its: EditTheme = OPENED.theme): Promise<void> {
  onPanel = { ...EDITOR, template: { ...OPENED, theme: its } };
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
        const { draft } = structuredClone(args) as { draft: EditTemplate };
        const revision = onPanel.revision + 1;
        onPanel = { ...onPanel, revision, bases: [...onPanel.bases, revision], template: { ...draft, theme: readOf(draft.theme) } };
        return { key: onPanel.key, label: onPanel.label, revision, notShown: null, still: null, pictures: {}, left: null };
      }
      default:
        return null;
    }
  });
  await open();
});

test("there are six themes, and the template is on one of them with values of its own", () => {
  expect(THEMES).toEqual(["default", "neon", "mosaico", "continuo", "arte", "cristal"]);
  expect(theme()).toEqual({ base: "arte", own: 3 });
});

describe.each(ASKED.map((one) => [one.name, one] as const))("on %s", (_, { theme: wanted }) => {
  /** The draft, as the window makes it. */
  const make = () => {
    store().setTheme(wanted.base);
    if (wanted.own === 0) store().dropOwnValues();
  };

  test("the draft is the one Rust was asked of, in each of the three", async () => {
    make();
    const draft = store().template!;
    expect(draft).toEqual({ ...OPENED, theme: wanted });
    invokeMock.mockClear();
    await lookEdit("mine.yaml", 3, 2, draft);
    await checkEdit("mine.yaml", 3, 2, draft);
    await saveEdit("mine.yaml", 3, 2, draft, false, null);
    const sent = invokeMock.mock.calls.map(([cmd, args]) => {
      const { base, revision, draft } = JSON.parse(JSON.stringify(args)) as { base: number; revision: number; draft: EditTemplate };
      return [cmd, revision, base, draft.theme];
    });
    expect(sent).toEqual(["look_edit", "check_edit", "save_edit"].map((cmd) => [cmd, 3, 2, wanted]));
  });

  test("once it is saved nothing is left to save, and undoing and doing it again goes on", async () => {
    make();
    const isAsItWas = wanted.base === OPENED.theme.base && wanted.own === OPENED.theme.own;
    expect(store().dirty).toBe(!isAsItWas);
    if (isAsItWas) return;
    const made = theme();
    await store().save();
    expect(sentTo("save_edit").at(-1)?.draft.theme).toEqual(wanted);
    expect(store().dirty, "Rust may write it in another way").toBe(false);
    while (store().canUndo) store().undo();
    expect(store().template).toEqual(OPENED);
    expect(store().dirty).toBe(true);
    await store().save();
    expect(sentTo("save_edit").at(-1)).toMatchObject({ base: EDITOR.revision, draft: { theme: OPENED.theme } });
    expect(store().dirty).toBe(false);
    while (store().canRedo) store().redo();
    expect(theme()).toEqual(made);
    expect(store().dirty).toBe(true);
  });
});

test("its own values stay with any theme, and go all at once", () => {
  for (const name of THEMES) {
    store().setTheme(name);
    expect(theme()).toEqual({ base: name, own: 3 });
  }
  store().dropOwnValues();
  expect(theme()).toEqual({ base: "cristal", own: 0 });
  store().undo();
  expect(theme()).toEqual({ base: "cristal", own: 3 });
});

test("each theme is undone alone", () => {
  store().setTheme("neon");
  store().setTheme("cristal");
  store().undo();
  expect(theme()?.base).toBe("neon");
  store().undo();
  expect(theme()?.base).toBe("arte");
  expect(store().canUndo).toBe(false);
  store().redo();
  store().redo();
  expect(theme()?.base).toBe("cristal");
});

test("the one it is on is no change", () => {
  store().setTheme("arte");
  expect(store().canUndo).toBe(false);
  expect(store().dirty).toBe(false);
  expect(theme()).toEqual(OPENED.theme);
});

test.each([
  ["writes none", null],
  ["writes it", "default"],
])("Plinth's own is no change for one that %s", async (_, base) => {
  for (const own of [0, 3]) {
    await open({ base, own });
    for (const same of [null, "default"]) {
      store().setTheme(same);
      expect(store().canUndo, `${own}, ${same}`).toBe(false);
      expect(store().dirty).toBe(false);
      expect(theme(), "it goes on as it is written").toEqual({ base, own });
    }
    // Nor once another one was chosen on the way.
    store().setTheme("neon");
    expect(store().dirty).toBe(true);
    store().setTheme("default");
    expect(store().dirty, `${own}, there and back`).toBe(false);
  }
});

test("without values of its own there are none to take away", async () => {
  await open({ base: "arte", own: 0 });
  store().dropOwnValues();
  expect(store().canUndo).toBe(false);
  expect(store().dirty).toBe(false);
});

test("how the buttons look is asked at once, and what is wrong a moment after, of the same draft", async () => {
  invokeMock.mockClear();
  store().setTheme("neon");
  expect(sentTo("look_edit")).toMatchObject([{ base: EDITOR.revision, draft: { theme: { base: "neon", own: 3 } } }]);
  await vi.waitFor(() => expect(sentTo("check_edit")).toMatchObject([{ draft: { theme: { base: "neon", own: 3 } } }]));
  expect(sentTo("save_edit")).toEqual([]);
});

test("the button and the page chosen stay", () => {
  store().showPage("/main");
  store().choose("heal");
  store().showPane("pages");
  store().setTheme("neon");
  store().dropOwnValues();
  expect([store().chosen, store().page, store().pane]).toEqual(["heal", "/main", "pages"]);
});

test("discarding brings the theme and its values back", () => {
  store().setTheme("neon");
  store().dropOwnValues();
  store().discard();
  expect(theme()).toEqual(OPENED.theme);
  expect(store().dirty).toBe(false);
});
