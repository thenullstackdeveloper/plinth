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
