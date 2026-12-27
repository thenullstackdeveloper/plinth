import type { Display } from "./adapters/panelApi";

/** Where a display is drawn in the map, in CSS pixels from its top left corner. */
export type Place = { left: number; top: number; width: number; height: number };

/** The gap between two displays that touch. */
const GAP = 4;

/** The smallest side a display is drawn with, so it can be picked: it is no longer to scale then. */
export const MIN_SIDE = 24;

/** The main display's index, or the first one's when none says it is, as Rust chooses it; -1 without displays. */
export function mainDisplay(displays: Display[]): number {
  const primary = displays.findIndex((display) => display.primary);
  return primary === -1 && displays.length > 0 ? 0 : primary;
}

/** `value` within 0 and `most`, or 0 when there is no room at all. */
function within(value: number, most: number): number {
  return Math.max(0, Math.min(value, most));
}

/**
 * The displays as the system arranges them, to scale inside `box` and centred
 * across it; `height` is what the map takes. Those that touch are drawn
 * `GAP` apart, and none is smaller than `MIN_SIDE`.
 */
export function layOut(
  displays: Display[],
  box: { width: number; height: number },
): { height: number; places: Place[] } {
  if (displays.length === 0) return { height: 0, places: [] };
  const left = Math.min(...displays.map((d) => d.x));
  const top = Math.min(...displays.map((d) => d.y));
  const width = Math.max(...displays.map((d) => d.x + d.width)) - left;
  const height = Math.max(...displays.map((d) => d.y + d.height)) - top;
  // Each display gives up its last GAP pixels, so the map can be GAP larger than the box.
  const scale = Math.min((box.width + GAP) / width, (box.height + GAP) / height);
  const drawn = {
    width: Math.max(MIN_SIDE, width * scale - GAP),
    height: Math.max(MIN_SIDE, height * scale - GAP),
  };
  const margin = (box.width - drawn.width) / 2;
  return {
    height: drawn.height,
    places: displays.map((d) => {
      const w = Math.max(MIN_SIDE, d.width * scale - GAP);
      const h = Math.max(MIN_SIDE, d.height * scale - GAP);
      return {
        left: margin + within((d.x - left) * scale, drawn.width - w),
        top: within((d.y - top) * scale, drawn.height - h),
        width: w,
        height: h,
      };
    }),
  };
}
