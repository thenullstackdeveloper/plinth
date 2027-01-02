import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { afterEach, beforeEach, expect, test, vi } from "vitest";

import { widgetCardsIn } from "../../e2e/fakeBackend";
import type { Editor, EditTemplate, PartValue, WidgetLooks } from "../adapters/panelApi";
import editorFixture from "../testing/fixtures/editor.json";
import answered from "../testing/fixtures/editor-widget-looks.json";
import { withoutParts, withPart } from "../widgets";
import { isLookPending, useEditorStore } from "./editorStore";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn() }));

const invokeMock = vi.mocked(invoke);
const listenMock = vi.mocked(listen);

/** Longer than the draft waits to be checked. */
const CHECKED_MS = 200;

const METER = "performance-meter";
const [CARD] = widgetCardsIn("en");
const [RADAR, , BAR] = CARD.looks;
/** What Rust opens for a template that changes the radar and the gauge. */
const OPENED = answered.opened as unknown as EditTemplate;
const EDITOR = { ...editorFixture, template: OPENED, widgets: [CARD] } as unknown as Editor;

type Save = { revision: number; base: number; draft: EditTemplate; folder: string | null };
let onPanel: Editor;
let saves: Save[];
/** The file each new picture is once it is saved. */
let files: Record<string, string>;
/** Whether the template is a file alone, which asks for its folder once. */
let asks: boolean;

/** `looks` as Rust reads them again: in another order, and with nothing that is empty. */
function readAgain(looks: Record<string, WidgetLooks> = {}): Pick<EditTemplate, "widgetLooks"> {
  const one = (value: PartValue): PartValue => {
    if (value.kind !== "image" || value.image.kind !== "new") return Object.fromEntries(Object.entries(value).reverse()) as PartValue;
    return { image: { path: files[value.image.id], kind: "file" }, kind: "image" };
  };
  const its = Object.entries(looks[METER] ?? {}).flatMap(([look, parts]) => {
    const all = Object.entries(parts).reverse();
    return all.length === 0 ? [] : [[look, Object.fromEntries(all.map(([part, value]) => [part, one(value)]))] as const];
  });
  return its.length === 0 ? {} : { widgetLooks: { [METER]: Object.fromEntries(its.reverse()) } };
}

async function backend(cmd: string, args: unknown): Promise<unknown> {
  switch (cmd) {
    case "open_editor":
      return structuredClone(onPanel);
    case "list_templates":
      return { active: { key: onPanel.key, label: onPanel.label }, app: null, waiting: null, locked: false, question: null, builtin: [], user: [] };
    case "save_edit": {
      const sent = structuredClone(args) as Save;
      if (asks && sent.folder === null) throw { message: "It has to be a folder.", original: null, changed: false, becomesFolder: "mine" };
      asks = false;
      saves.push(sent);
      const { widgetLooks, ...draft } = sent.draft;
      const revision = sent.revision + 1;
      onPanel = { ...onPanel, revision, bases: [...onPanel.bases, revision], template: { ...draft, ...readAgain(widgetLooks) } };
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
const looks = () => store().template?.widgetLooks;
const red: PartValue = { kind: "colour", colour: "#ff2030" };
const paint = (part: string, value: PartValue | null, join?: string) => store().change((template) => withPart(template, CARD, RADAR, part, value), { join });
const checked = () => vi.advanceTimersByTimeAsync(CHECKED_MS);

beforeEach(async () => {
  vi.useFakeTimers();
  onPanel = structuredClone(EDITOR);
  saves = [];
  files = {};
  asks = false;
  invokeMock.mockReset();
  invokeMock.mockImplementation(backend);
  listenMock.mockReset();
  listenMock.mockResolvedValue(() => {});
  useEditorStore.setState(useEditorStore.getInitialState(), true);
  await store().open();
  await checked();
});

afterEach(() => {
  vi.clearAllTimers();
  vi.useRealTimers();
});

test("a part is a change of the draft, and to put it back is none", () => {
  paint("signal", red);
  expect(looks()?.[METER].radar).toEqual({ ...OPENED.widgetLooks?.[METER].radar, signal: red });
  expect(store()).toMatchObject({ dirty: true, canUndo: true, problem: null });
  expect(store().template?.buttons, "no button is another one").toEqual(OPENED.buttons);
  paint("signal", { kind: "colour", colour: "#7dffa0" });
  expect(store().dirty, "as it is saved").toBe(false);
});

test("one back and all back are one step each", () => {
  paint("signal", null);
  store().change((template) => withoutParts(template, CARD, RADAR));
  expect(looks()).toEqual({ [METER]: { gauge: OPENED.widgetLooks?.[METER].gauge } });
  store().undo();
  expect(Object.keys(looks()?.[METER].radar ?? {}).sort()).toEqual(["signal_alarm", "turn"]);
  store().undo();
  expect(looks()).toEqual(OPENED.widgetLooks);
  expect(store()).toMatchObject({ dirty: false, canUndo: false });
  store().redo();
  store().redo();
  expect(looks()?.[METER].radar).toBeUndefined();
});

test("a colour that is gone over with the picker is undone at once", () => {
  for (const colour of ["#ff0000", "#ff1010", "#ff2030"]) paint("signal", { kind: "colour", colour }, "look:radar/signal");
  paint("mark", { kind: "colour", colour: "#00ff00" }, "look:radar/mark");
  store().undo();
  expect(looks()?.[METER].radar.signal).toEqual(red);
  store().undo();
  expect(looks()).toEqual(OPENED.widgetLooks);
  expect(store().canUndo).toBe(false);
});

test("what is saved is as it was read again, whatever the order, and nothing is left to save", async () => {
  paint("signal", red);
  await store().save();
  await checked();
  expect(saves[0].draft.widgetLooks?.[METER].radar.signal).toEqual(red);
  expect(Object.keys(store().template?.widgetLooks?.[METER] ?? {}), "Rust sends them in an order of its own").not.toEqual(Object.keys(saves[0].draft.widgetLooks?.[METER] ?? {}));
  expect(store()).toMatchObject({ dirty: false, canUndo: true, error: null });
  paint("signal", red);
  expect(store().dirty, "the same again is no change").toBe(false);
});

test("without any part left, empty or not there is the same", async () => {
  store().change(({ widgetLooks: _, ...template }) => ({ ...template, widgetLooks: { [METER]: { radar: {}, gauge: {} } } }));
  expect(store().dirty).toBe(true);
  await store().save();
  await checked();
  expect(store().template?.widgetLooks).toBeUndefined();
  expect(store()).toMatchObject({ dirty: false, error: null });
  store().change((template) => ({ ...template, widgetLooks: {} }));
  expect(store()).toMatchObject({ dirty: false });
});

test("undone after it was saved it is made of the text there was, and done again of the one there is", async () => {
  const first = store().base;
  paint("signal", red);
  const colours = structuredClone(looks());
  await store().save();
  await checked();
  for (let n = 0; n < 2; n += 1) {
    store().undo();
    expect(store()).toMatchObject({ dirty: true, base: first });
    expect(looks()).toEqual(OPENED.widgetLooks);
    await store().save();
    await checked();
    expect(saves.at(-1)).toMatchObject({ base: first, draft: { widgetLooks: OPENED.widgetLooks } });
    store().redo();
    expect(store().dirty).toBe(true);
    await store().save();
    await checked();
    expect(saves.at(-1)?.draft.widgetLooks).toEqual(colours);
    expect(store()).toMatchObject({ dirty: false, error: null });
  }
});

test("a new picture is its file once it is saved, in the draft and in what can be undone", async () => {
  const glass: PartValue = { kind: "image", image: { kind: "new", id: 3 } };
  files = { 3: "widgets/performance-meter/fire.svg" };
  const file = { kind: "image", image: { kind: "file", path: files[3] } };
  paint("glass", glass);
  paint("signal", red);
  await store().save();
  await checked();
  expect(saves[0].draft.widgetLooks?.[METER].radar.glass).toEqual(glass);
  expect(looks()?.[METER].radar.glass).toEqual(file);
  expect(store().dirty).toBe(false);
  files = {};
  store().undo();
  expect(looks()?.[METER].radar, "only the signal is undone").toEqual({ ...OPENED.widgetLooks?.[METER].radar, glass: file });
  await store().save();
  await checked();
  expect(saves[1].draft.widgetLooks?.[METER].radar.glass).toEqual(file);
  store().redo();
  expect(looks()?.[METER].radar.glass).toEqual(file);
});

test("a template of a single file asks for its folder for a colour too: with a no the change stays, and with a yes it is saved", async () => {
  onPanel = { ...onPanel, key: "mine.yaml", template: { ...onPanel.template, widgetLooks: undefined } };
  useEditorStore.setState(useEditorStore.getInitialState(), true);
  await store().open();
  asks = true;
  paint("signal", red);
  const first = store().save();
  await checked();
  expect(store()).toMatchObject({ askingFolder: "mine", dirty: true });
  store().answerFolder(false);
  await first;
  expect(store()).toMatchObject({ askingFolder: null, dirty: true, saving: false, error: null, canUndo: true });
  expect(looks()?.[METER].radar).toEqual({ signal: red });
  const again = store().save();
  await checked();
  store().answerFolder(true);
  await again;
  expect(saves.map(({ folder }) => folder), "it is asked and saved once").toEqual(["mine"]);
  expect(store()).toMatchObject({ dirty: false, askingFolder: null });
});

test("how a key looks is to come when its look is another one, and not for the others", () => {
  useEditorStore.setState({ looksOf: store().template, looksFailed: false });
  const pending = () => Object.fromEntries((store().template?.buttons ?? []).map((button) => [button.id, isLookPending(store(), button)]));
  expect(Object.values(pending()).some(Boolean)).toBe(false);
  store().change((template) => ({ ...template, widgetLooks: { ...template.widgetLooks, [METER]: { ...template.widgetLooks?.[METER], [BAR.id]: { fill: red } } } }));
  expect(pending()).toMatchObject({ bar: true, map: false, cpu: false });
});

test("to let the changes go takes the looks back to what is saved", () => {
  paint("signal", red);
  store().change((template) => withPart(template, CARD, BAR, "fill", red));
  store().discard();
  expect(looks()).toEqual(OPENED.widgetLooks);
  expect(store()).toMatchObject({ dirty: false });
  store().undo();
  expect(looks()?.[METER].bar).toEqual({ fill: red });
});
