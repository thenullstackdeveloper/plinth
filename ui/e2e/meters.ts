import type { WidgetDto } from "../src/adapters/panelApi";

/**
 * What the tests ask of the gauge and of the bar of Performance Meter, as they are painted: how each is drawn is of its
 * own file, `plugins/performance-meter/looks/gauge.svg` and `bar.svg`.
 *
 * The gauge is an arc of 270° about the middle of its drawing, which begins at the bottom on the left and goes round over
 * the top; the bar goes from side to side of its own. Each fills from its beginning as far as `fill` says, with `fill`,
 * `fill_warn` or `fill_alarm`, and the part that is empty is that same colour, much paler. Two thin lines of the colour of
 * the texts of the key are at `warn` and at `alarm`, and stand out of it, so they are seen over what is full.
 */

export const GAUGE = "performance-meter/gauge";
export const BAR = "performance-meter/bar";

/** The colours of what fills them, each far from the others and from the key they are on. */
export const FILLS = { ok: "#00d050", warn: "#d0b000", alarm: "#f03020" } as const;

/** A `look` at `percent`, or with no reading, with the limits at `warn` and `alarm`, as Rust sends it. */
export function meterAt(look: typeof GAUGE | typeof BAR, percent: number | null, [warn, alarm] = [70, 80]): WidgetDto {
  const fill = percent ?? 0;
  const level = percent === null || fill < warn ? "ok" : fill < alarm ? "warn" : "alarm";
  return {
    look,
    shape: look === BAR ? "wide" : "square",
    beats: false,
    level,
    numbers: { fill, points: Math.floor(fill / 10), mark: level === "warn" ? Math.max(1, Math.floor(warn / 10)) : 0, warn, alarm },
    parts: { fill: FILLS.ok, fill_warn: FILLS.warn, fill_alarm: FILLS.alarm },
    value: percent === null ? null : { text: String(percent), unit: "percent" },
    hideValue: false,
  };
}

/** The same with its number in gigabytes, already written. */
export const inGigabytes = (shown: WidgetDto, text: string): WidgetDto => ({ ...shown, value: { text, unit: "gb" } });

/** Where the drawing of `key` is from its texts, or `null` without one of the two. It runs in the page, so it uses nothing from here. */
export function placeIn(key: Element): "beside" | "over" | "under" | "across" | null {
  const drawing = [...key.querySelectorAll("*")].find((each) => each.shadowRoot !== null)?.shadowRoot?.querySelector("svg");
  const texts = [...key.querySelectorAll(".plinth-button__value, .plinth-button__label")].map((each) => {
    const range = document.createRange();
    range.selectNodeContents(each);
    const [letters, own] = [range.getBoundingClientRect(), each.getBoundingClientRect()];
    // What is cut of a text is not seen.
    if (getComputedStyle(each).overflow === "visible") return letters;
    return { left: Math.max(letters.left, own.left), top: Math.max(letters.top, own.top), bottom: Math.min(letters.bottom, own.bottom) };
  });
  if (!drawing || texts.length === 0) return null;
  const at = drawing.getBoundingClientRect();
  // A pixel or two of the box of a text are over its letters.
  if (texts.every((text) => at.bottom <= text.top + 2)) return "over";
  if (texts.every((text) => at.top >= text.bottom - 2)) return "under";
  return texts.every((text) => at.right <= text.left + 1) ? "beside" : "across";
}

/**
 * What is wrong with how what `key` shows fits in it, a line for each thing: a drawing or a text that goes out of it, a
 * text that is cut, or smaller than what is read, two of them one over the other, and a drawing too small to be seen. It
 * runs in the page, so it uses nothing from here.
 */
export function unfitIn(key: Element, least = 24): string[] {
  type Box = { left: number; top: number; right: number; bottom: number };
  const wrong: string[] = [];
  const inside = (element: Element): Box => {
    const { left, top } = element.getBoundingClientRect();
    const { clientLeft, clientTop, clientWidth, clientHeight } = element;
    return { left: left + clientLeft, top: top + clientTop, right: left + clientLeft + clientWidth, bottom: top + clientTop + clientHeight };
  };
  const over = (a: Box, b: Box) => Math.min(a.right, b.right) - Math.max(a.left, b.left) > 0.5 && Math.min(a.bottom, b.bottom) - Math.max(a.top, b.top) > 0.5;
  const isOut = (a: Box, of: Box) => a.left < of.left - 0.5 || a.right > of.right + 0.5 || a.top < of.top - 0.5 || a.bottom > of.bottom + 0.5;
  const whole = inside(key);

  const things: { name: string; of: Element | null; boxes: Box[] }[] = [];
  const host = [...key.querySelectorAll("*")].find((each) => each.shadowRoot !== null);
  const drawing = host?.shadowRoot?.querySelector("svg");
  if (!drawing) return ["there is no drawing"];
  const at = drawing.getBoundingClientRect();
  things.push({ name: "the drawing", of: null, boxes: [at] });
  // A bar is as wide as it takes, and need not be tall.
  const isWide = key.querySelector('[data-shape="wide"]') !== null;
  if (at.width < least || at.height < (isWide ? least / 3 : least)) wrong.push(`the drawing is ${Math.round(at.width)} by ${Math.round(at.height)}`);
  if (isWide && at.width < (whole.right - whole.left) * 0.75) wrong.push("the bar does not go from side to side");

  for (const element of key.querySelectorAll<HTMLElement>(".plinth-button__value, .plinth-button__label")) {
    const text = element.textContent ?? "";
    const style = getComputedStyle(element);
    if (parseFloat(style.fontSize) < 10) wrong.push(`«${text}» has letters of ${style.fontSize}`);
    const range = document.createRange();
    range.selectNodeContents(element);
    // The box of the letters is taller than they are, and than their line: what counts is the line.
    const boxes = [...range.getClientRects()]
      .filter(({ width }) => width > 0)
      .map(({ left, right, top, bottom }) => {
        const more = Math.max(0, (bottom - top - parseFloat(style.fontSize)) / 2);
        return { left, right, top: top + more, bottom: bottom - more };
      });
    if (boxes.length === 0) wrong.push(`«${text}» is not seen`);
    const isNumber = element.matches(".plinth-button__value");
    if (isNumber && new Set(boxes.map((box) => Math.round(box.top))).size > 1) wrong.push(`«${text}» is in two lines`);
    things.push({ name: `«${text}»`, of: element, boxes });
  }
  for (const thing of things) {
    for (let each = thing.of; each !== null && each !== key; each = each.parentElement) {
      if (getComputedStyle(each).overflow === "visible") continue;
      const limit = inside(each);
      if (!thing.boxes.some((box) => isOut(box, limit))) continue;
      if (!wrong.includes(`${thing.name} is cut`)) wrong.push(`${thing.name} is cut`);
      // What is left of it is what is seen.
      thing.boxes = thing.boxes
        .map((box) => ({ left: Math.max(box.left, limit.left), top: Math.max(box.top, limit.top), right: Math.min(box.right, limit.right), bottom: Math.min(box.bottom, limit.bottom) }))
        .filter((box) => box.right > box.left && box.bottom > box.top);
    }
    if (thing.boxes.some((box) => isOut(box, whole))) wrong.push(`${thing.name} goes out of its key`);
  }
  things.forEach((one, i) => {
    for (const other of things.slice(i + 1)) {
      if (one.boxes.some((a) => other.boxes.some((b) => over(a, b)))) wrong.push(`${one.name} is over ${other.name}`);
    }
  });
  return wrong;
}
