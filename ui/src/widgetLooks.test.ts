import { expect, test } from "vitest";

import { widgetCardsIn } from "../e2e/fakeBackend";
import type { EditTemplate, PartValue } from "./adapters/panelApi";
import { isLookPending } from "./store/editorStore";
import answered from "./testing/fixtures/editor-widget-looks.json";
import { looksInOneOrder, timesOf, withoutParts, withPart } from "./widgets";

const [METER] = widgetCardsIn("en");
const [radar, gauge, bar] = METER.looks;
const OPENED = answered.opened as unknown as EditTemplate;
const red: PartValue = { kind: "colour", colour: "#ff2030" };

test("what the template writes and the widget does not have stays when all of a look goes back", () => {
  const odd = withPart(withPart(OPENED, METER, radar, "echo", red), METER, radar, "signal", red);
  expect(withoutParts(odd, METER, radar).widgetLooks?.[METER.id].radar).toEqual({ echo: red });
  const none = withoutParts(odd, METER, radar);
  expect(withoutParts(none, METER, radar), "there is nothing else to take back").toBe(none);
});

test("only the keys of the look that changes are waited for", () => {
  const { editor } = { editor: { widgets: [METER] } } as unknown as Parameters<typeof isLookPending>[0];
  const pending = (template: EditTemplate) =>
    template.buttons.filter((button) => isLookPending({ looksOf: OPENED, looksFailed: false, template, editor }, button)).map(({ id }) => id);
  expect(pending(withPart(OPENED, METER, bar, "fill", red))).toEqual(["bar"]);
  expect(pending(withPart(OPENED, METER, radar, "signal", red))).toEqual(["radar"]);
  expect(pending(withoutParts(OPENED, METER, gauge))).toEqual(["gauge"]);
  expect(pending({ ...OPENED, widgetLooks: structuredClone(OPENED.widgetLooks) })).toEqual([]);
});

test("the looks are the same whatever their order and whatever is empty", () => {
  const ends: PartValue = { ms: 2000, kind: "time" };
  const one = { b: { x: { fill: red, turn: ends } }, a: { y: {} }, c: {} };
  const other = { b: { z: {}, x: { turn: { kind: "time", ms: 2000 } as const, fill: red } } };
  expect(looksInOneOrder(one)).toEqual(looksInOneOrder(other));
  expect(looksInOneOrder({})).toEqual(looksInOneOrder(undefined));
  const file = (path: string): PartValue => ({ kind: "image", image: { kind: "file", path } });
  expect(looksInOneOrder({ b: { x: { glass: file("a.png") } } })).not.toEqual(looksInOneOrder({ b: { x: { glass: file("b.png") } } }));
});

test("a time with little room has its ends and the one it comes with", () => {
  const part = { id: "blink", label: "Blink", kind: "time", min: 120, max: 180, default: 150 } as const;
  expect(timesOf(part, 150)).toEqual([120, 150, 180]);
  expect(timesOf(part, 999), "one that is out of it, written by hand, is seen").toEqual([120, 150, 180, 999]);
});
