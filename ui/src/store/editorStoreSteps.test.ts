import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { afterEach, beforeEach, expect, test, vi } from "vitest";

import { widgetCardsIn } from "../../e2e/fakeBackend";
import type { Editor, EditTemplate, PartValue } from "../adapters/panelApi";
import editorFixture from "../testing/fixtures/editor.json";
import answered from "../testing/fixtures/editor-widget-looks.json";
import { withPart } from "../widgets";
import { changeButton, useEditorStore } from "./editorStore";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn() }));

const invokeMock = vi.mocked(invoke);
const METER = "performance-meter";
const [CARD] = widgetCardsIn("en");
const [RADAR] = CARD.looks;
const OPENED = answered.opened as unknown as EditTemplate;
const red: PartValue = { kind: "colour", colour: "#ff2030" };
const HALF = { message: "The file was saved and the template was not.", original: null, changed: false, halfSaved: true, becomesFolder: null };

type Save = { revision: number; base: number; draft: EditTemplate };
let onPanel: Editor;
let saves: Save[];
/** The file each new picture is in the next save, by its number. */
let files: Record<string, string>;
/** What the next saves are refused with. */
let refusals: unknown[];

async function backend(cmd: string, args: unknown): Promise<unknown> {
  switch (cmd) {
    case "open_editor":
      return structuredClone(onPanel);
    case "list_templates":
      return { active: { key: onPanel.key, label: onPanel.label }, app: null, waiting: null, locked: false, question: null, builtin: [], user: [] };
    case "save_edit": {
      const sent = structuredClone(args) as Save;
      saves.push(sent);
      const refusal = refusals.shift();
      if (refusal !== undefined) throw refusal;
      const revision = onPanel.revision + 1;
      const template = JSON.parse(JSON.stringify(sent.draft), (_, value) => (value?.kind === "new" ? { kind: "file", path: files[value.id] } : value));
      onPanel = { ...onPanel, revision, bases: [...onPanel.bases, revision], template };
      return { key: onPanel.key, label: onPanel.label, revision, notShown: null, still: null, pictures: files, left: null };
    }
    case "check_edit":
    case "editor_unsaved":
      return null;
    default:
      throw new Error(`unexpected command ${cmd}`);
  }
}

const store = () => useEditorStore.getState();
const radar = () => store().template?.widgetLooks?.[METER].radar;
const paint = (part: string, value: PartValue | null) => store().change((template) => withPart(template, CARD, RADAR, part, value), {});
const checked = () => vi.advanceTimersByTimeAsync(200);
const save = async () => {
  await store().save();
  await checked();
};

beforeEach(async () => {
  vi.useFakeTimers();
  onPanel = structuredClone({ ...editorFixture, template: OPENED, widgets: [CARD] } as unknown as Editor);
  [saves, files, refusals] = [[], {}, []];
  invokeMock.mockReset();
  invokeMock.mockImplementation(backend);
  vi.mocked(listen).mockReset().mockResolvedValue(() => {});
  useEditorStore.setState(useEditorStore.getInitialState(), true);
  await store().open();
  await checked();
});

afterEach(() => {
  vi.clearAllTimers();
  vi.useRealTimers();
});

test("a picture that went from the glass to a button is still new in the steps where it is the glass", async () => {
  const picture = { kind: "new", id: 7 } as const;
  const glass = { kind: "image", image: picture } as const;
  paint("glass", glass);
  paint("glass", null);
  store().change((template) => changeButton(template, "map", (button) => ({ ...button, look: { ...button.look, image: picture } })), {});
  files = { 7: "images/fire.svg" };
  await save();
  expect(store().template?.buttons.find(({ id }) => id === "map")?.look.image).toEqual({ kind: "file", path: files[7] });
  store().undo();
  store().undo();
  expect(radar()?.glass, "no file of a widget is out of its folder").toEqual(glass);
  // And once it has one there, it is that.
  files = { 7: "widgets/performance-meter/fire.svg" };
  await save();
  expect(saves.at(-1)?.draft.widgetLooks?.[METER].radar.glass).toEqual(glass);
  expect(radar()?.glass).toEqual({ kind: "image", image: { kind: "file", path: files[7] } });
  expect(store()).toMatchObject({ dirty: false, error: null });
});

test("after a save by half there is something to save whatever is undone, and it is said until it is done", async () => {
  paint("signal", red);
  refusals = [HALF];
  await save();
  expect(store()).toMatchObject({ dirty: true, error: { message: HALF.message }, changedOutside: false });
  store().undo();
  expect(radar()).toEqual(OPENED.widgetLooks?.[METER].radar);
  expect(store(), "the new colours are still in the file").toMatchObject({ dirty: true, error: { message: HALF.message } });
  // Refused for something else, it is still so.
  refusals = [{ message: "The disk is full.", original: null, changed: false, becomesFolder: null }];
  await save();
  store().redo();
  store().undo();
  expect(store()).toMatchObject({ dirty: true });
  await save();
  expect(saves.at(-1)?.draft.widgetLooks).toEqual(OPENED.widgetLooks);
  expect(store()).toMatchObject({ dirty: false, error: null });
  paint("signal", red);
  store().undo();
  expect(store().dirty, "it is as any other again").toBe(false);
});

test("to let the changes go after a save by half is to have what the files say", async () => {
  paint("signal", red);
  refusals = [HALF];
  await save();
  onPanel = { ...onPanel, template: withPart(OPENED, CARD, RADAR, "signal", red) };
  await store().discard();
  await checked();
  expect(radar()?.signal).toEqual(red);
  expect(store()).toMatchObject({ dirty: false, error: null });
});
