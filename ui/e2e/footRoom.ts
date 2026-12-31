import type { Locator } from "@playwright/test";

/** What the letters of Segoe UI take under the line they stand on, at most, for their size. */
export const FOOT = 0.25;

/** The box of a letter of Segoe UI, for its size: over the line it stands on and under it. */
const [OVER, UNDER] = [1.079, 0.251];

/**
 * Of each of `names`, the room there is to be seen under the line its last letters stand on, for their size, if they were
 * those of Segoe UI, whatever the letters of this computer are: down to where it is cut, by itself or by what holds it.
 */
export const footRoom = (names: Locator): Promise<{ text: string; room: number }[]> =>
  names.evaluateAll(
    (all, [over, under]) =>
      all.map((name) => {
        const { fontSize, lineHeight, paddingBottom, overflowClipMargin } = getComputedStyle(name);
        const box = name.getBoundingClientRect();
        // It may be drawn in small.
        const drawn = box.height / (name as HTMLElement).offsetHeight;
        let end = box.bottom + (parseFloat(overflowClipMargin) || 0) * drawn;
        for (let holder = name.parentElement; holder !== null; holder = holder.parentElement) {
          if (getComputedStyle(holder).overflowY === "visible") continue;
          const border = parseFloat(getComputedStyle(holder).borderBottomWidth) * drawn;
          end = Math.min(end, holder.getBoundingClientRect().bottom - border);
        }
        const size = parseFloat(fontSize);
        const line = (parseFloat(lineHeight) - (over + under) * size) / 2 + under * size;
        const foot = box.bottom - (parseFloat(paddingBottom) + line) * drawn;
        return { text: name.textContent ?? "", room: (end - foot) / drawn / size };
      }),
    [OVER, UNDER],
  );
