import { cleanup, render, screen, within } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";

import { widgetCardsIn } from "../../../e2e/fakeBackend";
import type { PartValue } from "../../adapters/panelApi";
import { WidgetParts, type WidgetPartsProps } from "./WidgetParts";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));

afterEach(cleanup);

const [card] = widgetCardsIn("en");
const [radar, gauge, bar] = card.looks;

function draw(props: Partial<WidgetPartsProps> = {}) {
  const all = { card, look: radar, parts: {}, keys: 1, images: {}, readOnly: false, onPart: vi.fn(), onAllBack: vi.fn(), onPicture: vi.fn() };
  return render(<WidgetParts {...all} {...props} />).container;
}

const partsIn = (name: string) => [...screen.getByRole("group", { name }).querySelectorAll("[data-part]")].map((one) => one.getAttribute("data-part"));

test("those of the drawing and those of the key are apart, in the order of the levels, with the pictures and the times last", () => {
  draw();
  expect(partsIn("On the drawing")).toEqual(["signal", "mark", "signal_alarm", "turn"]);
  expect(partsIn("On the key")).toEqual(["key_alarm", "text_alarm", "border_alarm", "glass", "glass_alarm"]);
  for (const look of [gauge, bar]) {
    cleanup();
    draw({ look });
    expect(partsIn("On the drawing")).toEqual(["fill", "fill_warn", "fill_alarm"]);
    expect(partsIn("On the key")).toEqual(["key_warn", "text_warn", "border_warn", "key_alarm", "text_alarm", "border_alarm", "glass", "glass_warn", "glass_alarm"]);
  }
});

test.each([
  [2000, "2 s"],
  [2500, "2.5 s"],
  [2250, "2.25 s"],
  [1999, "1.999 s"],
])("a turn of %i ms is said as it is: %s", (ms, said) => {
  draw({ parts: { turn: { kind: "time", ms } } });
  const turn = screen.getByRole<HTMLSelectElement>("combobox", { name: "One turn" });
  expect(turn.selectedOptions[0].textContent).toBe(said);
});

test("over a picture, whosever it is, it says that nothing is measured as Rust says it", () => {
  const said = (props: Partial<WidgetPartsProps>) => {
    const text = within(draw(props)).getByRole("status").textContent;
    cleanup();
    return text;
  };
  const signal: PartValue = { kind: "colour", colour: "#7dffa0" };
  const colours = { colours: { signal: "#7dffa0" }, failures: [] };
  // That of the button or of its page is in none of the parts.
  expect(said({ parts: { signal }, colours: { ...colours, overImage: true } })).toMatch(/over an image/i);
  expect(said({ parts: { signal }, colours })).toBe("");
  expect(said({ parts: { signal } })).toBe("");
});
