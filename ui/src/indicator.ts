/** The side of a page dot in the sidebar's indicator strip, in pixels. */
export const DOT_PX = 6;
/** The space between two page dots, in pixels. */
export const DOT_GAP_PX = 6;

/**
 * Whether `count` page dots, with the gaps between them, fit a strip
 * `widthPx` wide. When they do not, the strip shows a counter instead.
 */
export function dotsFit(count: number, widthPx: number): boolean {
  return count * DOT_PX + (count - 1) * DOT_GAP_PX <= widthPx;
}

/** Between two folders of the strip's path. */
const SEPARATOR = " › ";
/** Before a path whose outer folders were dropped. */
const DROPPED = "… › ";

/**
 * The text of the strip inside a folder: the `names` of the open folders,
 * outermost first, then `counter` (` · 1/2`, or `""` with one page). When the
 * whole path does not fit, the outer folders go first, one at a time, behind
 * `… › `, so the current folder always shows: the first text `fits` takes,
 * or the last folder alone if none does.
 */
export function trailText(names: string[], counter: string, fits: (text: string) => boolean): string {
  const text = (from: number) => (from > 0 ? DROPPED : "") + names.slice(from).join(SEPARATOR) + counter;
  const last = Math.max(names.length - 1, 0);
  for (let from = 0; from < last; from++) {
    if (fits(text(from))) return text(from);
  }
  return text(last);
}
