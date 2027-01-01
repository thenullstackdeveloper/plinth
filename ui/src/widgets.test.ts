import { describe, expect, test } from "vitest";

import { widgetCardsIn } from "../e2e/fakeBackend";
import type { EditAction, EditButton, EditFace } from "./adapters/panelApi";
import { statesOf, withTap } from "./buttonStates";
import { type Say } from "./keyNames";
import { NO_LOOK } from "./look";
import answered from "./testing/fixtures/editor-widgets.json";
import names from "./testing/fixtures/widget-names.json";
import units from "./testing/fixtures/widget-units.json";
import { CATALOGUES } from "./texts";
import { LANGUAGES } from "./texts/languages";
import { canBeWidget, GIGABYTES, lostAsWidget, lostAtLimits, toWidget, withWidget } from "./widgets";

const [METER] = widgetCardsIn("en");
const keys = (key: string): EditAction => ({ kind: "keys", keys: [key] });

/** What Rust opens: `cpu` has all a button can have, and `memory` is in gigabytes. */
const buttonOf = (id: string): EditButton => {
  const found = (answered.opened.buttons as unknown as EditButton[]).find((button) => button.id === id);
  if (found === undefined) throw new Error(`there is no ${id}`);
  return found;
};
const [CPU, MEMORY, RADAR, GAUGE, BAR, MAP] = ["cpu", "memory", "radar", "gauge", "bar", "map"].map(buttonOf);

describe("a text of the CPU or the memory", () => {
  test("only what shows one of them, on a page, can be a widget", () => {
    expect([CPU, MEMORY].map(canBeWidget)).toEqual([true, true]);
    // One that is a widget already, and one that shows nothing or something else.
    expect([RADAR, GAUGE, BAR, MAP, { ...MAP, shows: true }].map(canBeWidget)).toEqual([false, false, false, false, false]);
    // The sidebar takes no widget.
    expect(canBeWidget({ ...CPU, place: { kind: "sidebar" } })).toBe(false);
  });

  test("it keeps all that a widget takes, and loses the rest", () => {
    const before = structuredClone(CPU);
    const { label, look, faces, reads, widget, ...rest } = toWidget(CPU, METER);
    const { label: _label, look: was, faces: _faces, reads: _reads, ...kept } = CPU;
    expect(rest, "its place, its size and what it does, in each language").toEqual(kept);
    expect(label).toBe("CPU");
    expect(look).toEqual({ ...was, icon: null, sublabel: null });
    expect(look).toMatchObject({ tone: "warning", image: { kind: "file", path: "img/fire.svg" }, style: was.style });
    expect(faces).toEqual([]);
    expect(reads ?? null).toBeNull();
    expect(widget).toEqual({ name: "performance-meter", look: "radar", params: { measure: "cpu" }, hideValue: false });
    expect(CPU, "what there was is not touched").toEqual(before);
  });

  test("the memory in gigabytes goes on in gigabytes, and in percent nothing is said of it", () => {
    const converted = toWidget(MEMORY, METER);
    expect(converted).toMatchObject({ label: "RAM", widget: { params: { measure: "memory", unit: "gb" } } });
    const inPercent = toWidget({ ...MEMORY, reads: { measure: "memory", unit: "percent" } }, METER);
    expect(inPercent.widget?.params).toEqual({ measure: "memory" });
  });

  test("it is what Rust writes, and it says it in the same words", () => {
    const asked = answered.asked.filter(({ name }) => name.endsWith("is a widget now"));
    expect(asked).toHaveLength(2);
    for (const { draft } of asked) {
      for (const one of draft.buttons as unknown as EditButton[]) {
        const was = buttonOf(one.id);
        if (was.reads == null || one.widget == null) continue;
        expect({ ...toWidget(was, METER), reads: undefined }).toEqual({ ...one, reads: undefined });
      }
    }
  });

  test.each(names)("$text of $measure is called $becomes", ({ text, measure, becomes }) => {
    const reads = { measure: measure as "cpu" | "memory", unit: "percent" as const };
    expect(toWidget({ ...CPU, label: text, reads }, METER).label).toBe(becomes);
  });

  const plain: EditButton = { ...CPU, look: { ...CPU.look, icon: null, sublabel: null }, faces: [] };
  const limit: EditFace = { value: "above 80", label: null, labelLanguage: null, tap: null, look: NO_LOOK };
  test.each<[what: string, of: EditButton, lost: string[]]>([
    ["all of them", CPU, ["icon", "limits", "secondText"]],
    ["nothing, though it has a picture, a tone and colours", plain, []],
    ["its icon", { ...plain, look: { ...plain.look, icon: CPU.look.icon } }, ["icon"]],
    ["its second text", { ...plain, look: { ...plain.look, sublabel: "now" } }, ["secondText"]],
    // Empty is that only other languages than the one of the window have it.
    ["its second text in another language", { ...plain, look: { ...plain.look, sublabel: "" } }, ["secondText"]],
    ["the colours of a limit", { ...plain, faces: [{ ...limit, look: { ...NO_LOOK, tone: "danger" } }] }, ["limits"]],
    ["the picture of a limit", { ...plain, faces: [{ ...limit, look: CPU.faces[0].look }] }, ["limits"]],
    ["the keys of a limit", { ...plain, faces: [{ ...limit, tap: keys("h") }] }, ["limits"]],
    ["nothing, with a limit that has nothing of its own", { ...plain, faces: [limit] }, []],
  ])("what goes with it is said one by one: %s", (_, button, lost) => {
    expect([...lostAsWidget(button)].sort()).toEqual(lost);
  });
});

describe("what a widget measures", () => {
  const measures = (measure: string) => ({ params: { measure } });
  test("its name goes with it if it is the one of Plinth, and back", () => {
    const memory = withWidget(RADAR, measures("memory"));
    expect(memory).toMatchObject({ label: "RAM", widget: { name: "performance-meter", params: { measure: "memory" } } });
    expect(withWidget(memory, measures("cpu")).label).toBe("CPU");
    // Where nothing says what it measures, it is the CPU.
    expect(RADAR.widget?.params).toEqual({});
  });

  test.each(["Load", "cpu", "CPU 1", "", "RAM"])("the one of the user stays: %j", (label) => {
    expect(withWidget({ ...RADAR, label }, measures("memory")).label).toBe(label);
  });

  test("another look, or to hide the number, changes nothing else", () => {
    const gauge = withWidget(RADAR, { look: "gauge" });
    expect(gauge).toEqual({ ...RADAR, widget: { ...RADAR.widget, look: "gauge" } });
    expect(withWidget(gauge, { hideValue: true }).widget).toMatchObject({ look: "gauge", hideValue: true });
  });
});

describe("its tap", () => {
  const say = CATALOGUES.en.editor as unknown as Say;
  test("one that turns the lock has no look for being on", () => {
    expect(statesOf(BAR, say)).toEqual([]);
  });

  test("whatever its tap is, and without any, it is still a widget", () => {
    for (const action of [keys("x"), null, { kind: "app", action: "app.toggle_mouse_guard" } as const]) {
      for (const before of [undefined, BAR]) {
        expect(withTap(BAR, action, before)).toEqual({ ...BAR, tap: action });
      }
    }
    expect(withTap(RADAR, BAR.tap)).toEqual({ ...RADAR, tap: BAR.tap });
  });
});

describe("the unit that goes with the value", () => {
  test.each(units)("$text in $language is called $becomes", ({ text, language, becomes }) => {
    const memory = { ...MEMORY, label: text, labelLanguage: language };
    expect(toWidget(memory, METER).label).toBe(becomes);
  });

  test("it is the one the panel writes in each language", () => {
    const written = (language: string) =>
      new Intl.NumberFormat(language, { style: "unit", unit: "gigabyte" }).formatToParts(0).find(({ type }) => type === "unit")?.value;
    for (const { tag } of LANGUAGES) expect(GIGABYTES[tag] ?? "GB", tag).toBe(written(tag));
    for (const [tag, unit] of Object.entries(GIGABYTES)) expect(unit, tag).toBe(written(tag));
  });
});

test("what a text no longer does past a limit is told apart: how it looks, what it says and what it sends", () => {
  const limit: EditFace = { value: "above 80", label: null, labelLanguage: null, tap: null, look: NO_LOOK };
  const at = (...faces: Partial<EditFace>[]) => lostAtLimits({ ...CPU, faces: faces.map((face) => ({ ...limit, ...face })) });
  const nothing = { looks: false, says: false, sends: false };
  expect(at()).toEqual(nothing);
  expect(at({})).toEqual(nothing);
  expect(at({}, { look: { ...NO_LOOK, tone: "danger" } })).toEqual({ ...nothing, looks: true });
  expect(at({ look: { ...NO_LOOK, style: { "color.button.border": "#ffffff" } } })).toEqual({ ...nothing, looks: true });
  expect(at({ label: "HOT" })).toEqual({ ...nothing, says: true });
  // Empty, and only in another language than the one of the window.
  expect(at({ label: "" })).toEqual({ ...nothing, says: true });
  expect(at({ labelLanguage: "es" })).toEqual({ ...nothing, says: true });
  expect(at({ look: { ...NO_LOOK, sublabel: "now" } })).toEqual({ ...nothing, says: true });
  expect(at({ tap: keys("h") })).toEqual({ ...nothing, sends: true });
  expect(at({ tap: keys("h") }, { label: "HOT" })).toEqual({ ...nothing, says: true, sends: true });
});
