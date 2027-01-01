import type { WidgetDto } from "../src/adapters/panelApi";

/**
 * What the tests ask of the radar of Performance Meter, and no more: how it looks is its drawing's to say.
 *
 * Its place. `WidgetCell` puts the drawing, an `<svg>`, in an open shadow root, the only one in the key. What the widget
 * says is on the host of that root: `data-level`, and each number as `data-<name>`.
 *
 * Its marks, in `plugins/performance-meter/looks/radar.svg`:
 * - `.dot`, ten of them, always there and in the order of their tens: the first is that of 10 %. Each is one shape with a
 *   `fill` of its own, and has its place, which never changes. One that is seen may beat, but never under an opacity of
 *   0.3, and with its animation off it is whole. One that is not seen has an opacity of 0.
 * - `.sweep`, one, what turns: a single animation on itself, about the middle of the drawing. The dots are over it.
 *
 * Its colours, by what `parts` gives: `signal`, `signal_alarm` in the alarm, and `mark` for the dot of the warning. The
 * tests only ask whether a dot is red, and whether it is as it was.
 */

export const RADAR = "performance-meter/radar";

/** The radar with the colours of a green screen, one turn every four seconds, saying what `said` has. */
export function radarSaying(said: Pick<WidgetDto, "level" | "numbers" | "value">): WidgetDto {
  return {
    look: RADAR,
    shape: "square",
    beats: true,
    parts: { signal: "#7dffa0", signal_alarm: "#ff7a5c", mark: "#ff5a3c", turn: "4000ms" },
    hideValue: false,
    ...said,
  };
}

const percent = (text: string): WidgetDto["value"] => ({ text, unit: "percent" });

// What the brain answers, written by hand: when it warns is its own, and its tests are those of Rust.
export const CPU_0 = radarSaying({ level: "ok", numbers: { fill: 0, points: 0, mark: 0, warn: 70, alarm: 80 }, value: percent("0") });
export const CPU_46 = radarSaying({ level: "ok", numbers: { fill: 46, points: 4, mark: 0, warn: 70, alarm: 80 }, value: percent("46") });
export const CPU_74 = radarSaying({ level: "warn", numbers: { fill: 74, points: 7, mark: 7, warn: 70, alarm: 80 }, value: percent("74") });
export const CPU_91 = radarSaying({ level: "alarm", numbers: { fill: 91, points: 9, mark: 0, warn: 70, alarm: 80 }, value: percent("91") });
export const MEMORY_82 = radarSaying({ level: "ok", numbers: { fill: 82, points: 8, mark: 0, warn: 85, alarm: 95 }, value: percent("82") });
export const MEMORY_88 = radarSaying({ level: "warn", numbers: { fill: 88, points: 8, mark: 8, warn: 85, alarm: 95 }, value: percent("88") });
/** What cannot be read. */
export const UNREAD = radarSaying({ level: "ok", numbers: { fill: 0, points: 0, mark: 0, warn: 70, alarm: 80 }, value: null });

/** A dot as it is painted: whether it is seen, its middle from that of the drawing, its size and its colour. */
export type Dot = { seen: "yes" | "no" | "half"; x: number; y: number; size: number; colour: [number, number, number] };

/** The dots of the radar in `key`, in order, or `null` if it has no drawing. It runs in the page, so it uses nothing from here. */
export function dotsIn(key: Element): Dot[] | null {
  const host = [...key.querySelectorAll("*")].find((each) => each.shadowRoot !== null);
  const drawing = host?.shadowRoot?.querySelector("svg");
  if (host === undefined || !drawing) return null;
  const canvas = document.createElement("canvas");
  canvas.width = canvas.height = 1;
  const context = canvas.getContext("2d", { willReadFrequently: true });
  if (context === null) throw new Error("no 2d context");
  const middle = drawing.getBoundingClientRect();
  return [...drawing.querySelectorAll(".dot")].map((dot) => {
    // All that is over it counts, up to the key.
    let opacity = Number(getComputedStyle(dot).fillOpacity);
    for (let each: Element | null = dot; each !== null && each !== key; each = each.parentElement ?? (each === host ? null : host)) {
      const { opacity: own, display } = getComputedStyle(each);
      opacity *= display === "none" ? 0 : Number(own);
    }
    const { fill, visibility } = getComputedStyle(dot);
    const box = dot.getBoundingClientRect();
    if (visibility !== "visible" || box.width === 0) opacity = 0;
    context.clearRect(0, 0, 1, 1);
    context.fillStyle = "#000";
    context.fillStyle = fill;
    context.fillRect(0, 0, 1, 1);
    const [r, g, b, a] = context.getImageData(0, 0, 1, 1).data;
    opacity *= a / 255;
    return {
      seen: opacity >= 0.29 ? ("yes" as const) : opacity === 0 ? ("no" as const) : ("half" as const),
      x: box.x + box.width / 2 - (middle.x + middle.width / 2),
      y: box.y + box.height / 2 - (middle.y + middle.height / 2),
      size: box.width,
      colour: [r, g, b] as [number, number, number],
    };
  });
}

/** Whether a colour is red to the eye, whichever red it is. */
export function isRed([r, g, b]: readonly number[]): boolean {
  return r >= 120 && r - g >= 50 && r - b >= 50;
}

/**
 * What turns in the radar of `key`: how long a turn takes, how many there are and whether it goes, the angle it has each
 * quarter of a turn, and how far its middle is from that of the drawing. It looks at each moment, and waits for none.
 */
export function turnIn(key: Element) {
  const root = [...key.querySelectorAll("*")].find((each) => each.shadowRoot !== null)?.shadowRoot;
  const [drawing, sweep] = [root?.querySelector("svg"), root?.querySelector(".sweep")];
  if (!drawing || !sweep) return null;
  const all = sweep.getAnimations();
  if (all.length !== 1) throw new Error(`${all.length} animations on .sweep`);
  const [turn] = all;
  const { duration, iterations } = turn.effect!.getComputedTiming();
  const state = turn.playState;
  const was = turn.currentTime;
  turn.pause();
  const at = (part: number) => {
    turn.currentTime = Number(duration) * part;
    const { a, b } = new DOMMatrix(getComputedStyle(sweep).transform);
    const { x, y, width, height } = sweep.getBoundingClientRect();
    return { angle: (Math.round((Math.atan2(b, a) * 180) / Math.PI) + 360) % 360, x: x + width / 2, y: y + height / 2 };
  };
  const quarters = [0, 0.25, 0.5, 0.75].map(at);
  turn.currentTime = was;
  turn.play();
  const box = drawing.getBoundingClientRect();
  // Half a turn apart, whatever its shape, the middle of both is what it turns about.
  const [start, , half] = quarters;
  const off = Math.hypot((start.x + half.x) / 2 - (box.x + box.width / 2), (start.y + half.y) / 2 - (box.y + box.height / 2));
  return { duration, iterations, state, angles: quarters.map(({ angle }) => angle), off };
}
