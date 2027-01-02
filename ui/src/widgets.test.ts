import { describe, expect, test } from "vitest";

import { widgetCardsIn } from "../e2e/fakeBackend";
import type { EditAction, EditButton, EditFace, EditTemplate, PartValue } from "./adapters/panelApi";
import { statesOf, withTap } from "./buttonStates";
import { type Say } from "./keyNames";
import { NO_LOOK } from "./look";
import answeredLooks from "./testing/fixtures/editor-widget-looks.json";
import answered from "./testing/fixtures/editor-widgets.json";
import names from "./testing/fixtures/widget-names.json";
import units from "./testing/fixtures/widget-units.json";
import { CATALOGUES } from "./texts";
import { LANGUAGES } from "./texts/languages";
import { canBeWidget, GIGABYTES, keysWith, lostAsWidget, lostAtLimits, partsOf, timesOf, toWidget, withoutParts, withPart, withWidget } from "./widgets";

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

describe("what a template changes of a look", () => {
  /** What Rust opens: a radar with its signal, its signal in the alarm and its turn, and a gauge with its fill. */
  const OPENED = answeredLooks.opened as unknown as EditTemplate;
  const lookOf = (id: string) => {
    const look = METER.looks.find((one) => one.id === id);
    if (look === undefined) throw new Error(`there is no ${id}`);
    return look;
  };
  const [radar, gauge, bar] = ["radar", "gauge", "bar"].map(lookOf);
  const red: PartValue = { kind: "colour", colour: "#ff2030" };
  const draftOf = (name: string) => answeredLooks.asked.find((one) => one.name === name)?.draft as unknown as EditTemplate;

  test("the parts of each look are those of the template, and none without any", () => {
    expect(partsOf(OPENED, METER, radar)).toEqual({
      signal: { kind: "colour", colour: "#7dffa0" },
      signal_alarm: { kind: "colour", colour: "#ff7a5c" },
      turn: { kind: "time", ms: 2000 },
    });
    expect(partsOf(OPENED, METER, bar)).toEqual({});
    const { widgetLooks: _, ...bare } = OPENED;
    expect(partsOf(bare, METER, radar)).toEqual({});
  });

  test("one is changed, or goes, and the rest of the template stays", () => {
    const before = structuredClone(OPENED);
    for (const [name, made] of [
      ["another signal", withPart(OPENED, METER, radar, "signal", red)],
      ["the first part of a look", withPart(OPENED, METER, bar, "fill", { kind: "colour", colour: "#102030" })],
      ["another turn", withPart(OPENED, METER, radar, "turn", { kind: "time", ms: 12_500 })],
      ["one back", withPart(OPENED, METER, radar, "signal", null)],
      ["all of a look back", withoutParts(OPENED, METER, radar)],
      ["a new glass", withPart(OPENED, METER, radar, "glass", { kind: "image", image: { kind: "new", id: 7 } })],
    ] as const) {
      expect(made, `${name}: it is what Rust is asked`).toEqual(draftOf(name));
    }
    expect(OPENED, "what there was is not touched").toEqual(before);
  });

  test("with the last part goes the look, and with the last look all of it", () => {
    const one = withPart(OPENED, METER, gauge, "fill", null);
    expect(Object.keys(one.widgetLooks?.[METER.id] ?? {})).toEqual(["radar"]);
    const none = withoutParts(one, METER, radar);
    expect(none.widgetLooks).toBeUndefined();
    const again = withPart(none, METER, gauge, "fill", { kind: "colour", colour: "#33ccff" });
    expect(again.widgetLooks).toEqual({ [METER.id]: { gauge: { fill: { kind: "colour", colour: "#33ccff" } } } });
    // With nothing to take away it is the same template, and not another one that says the same.
    expect(withPart(OPENED, METER, bar, "fill", null)).toBe(OPENED);
    expect(withoutParts(OPENED, METER, bar)).toBe(OPENED);
  });

  test("the keys it changes are those with that look, wherever they are", () => {
    expect([radar, gauge, bar].map((look) => keysWith(OPENED, METER, look))).toEqual([1, 1, 1]);
    const inFolder = { kind: "page", folder: "raid", page: "one" } as const;
    const widget = (look: string | null, name = METER.id) => ({ name, look, params: {}, hideValue: false });
    const more: EditButton[] = [
      // One that says none has the first one, and so has one whose look the widget does not have.
      { ...RADAR, id: "a", widget: widget(null) },
      { ...RADAR, id: "b", widget: widget("sonar") },
      { ...RADAR, id: "c", widget: widget("radar"), place: inFolder },
      { ...RADAR, id: "d", widget: widget("radar"), place: { ...inFolder, page: "two" } },
      { ...RADAR, id: "e", widget: widget("bar") },
      // Another widget with a look of that name is another thing.
      { ...RADAR, id: "f", widget: widget("radar", "my-clock") },
    ];
    const template = { ...OPENED, buttons: [...OPENED.buttons, ...more] };
    expect([radar, gauge, bar].map((look) => keysWith(template, METER, look))).toEqual([5, 1, 2]);
  });

  test("the times go from the least to the most, and the one there is can always be seen", () => {
    const turn = radar.parts.find(({ id }) => id === "turn");
    if (turn === undefined) throw new Error("a radar turns");
    for (const now of [1000, 4000, 20_000, 2500, 12_500, 19_999]) {
      const all = timesOf(turn, now);
      expect([all[0], all.at(-1)], `${now}`).toEqual([1000, 20_000]);
      expect(all, `${now}`).toContain(now);
      expect(all, `${now}: the one it comes with`).toContain(4000);
      expect(all, `${now}: each once and in order`).toEqual([...new Set(all)].sort((a, b) => a - b));
      expect(all.length, `${now}: not too many to choose from`).toBeLessThanOrEqual(25);
    }
    expect(timesOf(turn, 4000).length).toBeGreaterThanOrEqual(5);
  });
});
