import type { Locator } from "@playwright/test";

/**
 * The texts under `root` that are not whole on screen. The box of a `Range` is the one of all its
 * letters, also those that an ellipsis takes the place of, which `scrollWidth` may not count. It is
 * looked at word by word: where the spaces are kept, the one that ends a line may hang out of it. The
 * label of a button that hides it is not on screen. It runs in the page, so it only uses what is in it.
 */
export function cutTextsIn(root: Element): string[] {
  const cut: string[] = [];
  const texts = document.createTreeWalker(root, NodeFilter.SHOW_TEXT);
  while (texts.nextNode()) {
    const text = texts.currentNode;
    if (text.textContent?.trim() === "") continue;
    if (text.parentElement?.closest(".plinth-visually-hidden")) continue;
    const words = [...(text.textContent ?? "").matchAll(/\S+/g)].map((word) => {
      const range = document.createRange();
      range.setStart(text, word.index);
      range.setEnd(text, word.index + word[0].length);
      return range;
    });
    const limits = [new DOMRect(0, 0, window.innerWidth, window.innerHeight)];
    for (let element = text.parentElement; element !== null; element = element.parentElement) {
      if (getComputedStyle(element).overflow !== "visible") limits.push(element.getBoundingClientRect());
    }
    // Half a pixel of rounding across, and two down: the box of a text is taller than its letters. It
    // is also taller than its line in the font of Windows, and more so the larger the label is.
    const inLine = parseFloat(getComputedStyle(text.parentElement!).lineHeight) || Infinity;
    const down = 2 + Math.max(0, (words[0].getClientRects()[0].height - inLine) / 2);
    const whole = words
      .map((word) => word.getBoundingClientRect())
      .every((letters) =>
        limits.every(
          (limit) =>
            letters.left >= limit.left - 0.5 &&
            letters.right <= limit.right + 0.5 &&
            letters.top >= limit.top - down &&
            letters.bottom <= limit.bottom + down,
        ),
      );
    if (!whole) cut.push(text.textContent ?? "");
  }
  return cut;
}

/**
 * The words under `root` that go on in another line, each with its text. Only of the letters that are
 * written with spaces between words: Chinese, Japanese and Korean change line anywhere. It runs in the
 * page, so it only uses what is in it.
 */
export function splitWordsIn(root: Element): string[] {
  const split: string[] = [];
  const texts = document.createTreeWalker(root, NodeFilter.SHOW_TEXT);
  while (texts.nextNode()) {
    const text = texts.currentNode as Text;
    if (text.parentElement?.closest(".plinth-visually-hidden")) continue;
    for (const { 0: word, index } of text.data.matchAll(/[\p{Script=Latin}\p{Script=Cyrillic}\p{M}]+/gu)) {
      const range = document.createRange();
      // The box of a soft hyphen that is drawn counts as one of the letter after it.
      range.setStart(text, text.data[index - 1] === "\u00ad" ? index + 1 : index);
      range.setEnd(text, index + word.length);
      const lines = new Set([...range.getClientRects()].map(({ top }) => Math.round(top)));
      if (lines.size > 1) split.push(`${word} (${text.data})`);
    }
  }
  return split;
}

/**
 * Leaves the texts of every key under `root` without `share` of the room they have in it, which is what
 * its edge, its padding and an icon beside them leave; with 0, as they were. Gives the room of each, by
 * what it says. The letters keep their size. It runs in the page.
 */
function takeRoomIn(root: Element, share: number): Record<string, number> {
  const rooms: Record<string, number> = {};
  for (const texts of root.querySelectorAll<HTMLElement>(".plinth-button__text")) {
    const key = texts.closest(".plinth-button")!;
    const { paddingLeft, paddingRight, borderLeftWidth, borderRightWidth } = getComputedStyle(key);
    let room = key.getBoundingClientRect().width;
    for (const taken of [paddingLeft, paddingRight, borderLeftWidth, borderRightWidth]) room -= parseFloat(taken);
    const icon = key.querySelector(".plinth-button__icon");
    if (icon && icon.getBoundingClientRect().bottom > texts.getBoundingClientRect().top + 1) {
      room -= icon.getBoundingClientRect().width + parseFloat(getComputedStyle(icon).marginRight);
    }
    // As `roomWithout`, which is not in the page.
    texts.style.maxWidth = share === 0 ? "" : `${Math.floor(room * (1 - share) * 64) / 64}px`;
    for (const line of texts.children) rooms[line.textContent ?? ""] = room;
  }
  return rooms;
}

/**
 * What is left of `room` pixels without `share` of it, in the 64ths of a pixel that Chromium lays out in:
 * it takes any other width for one of those near it, and not for the same in a width as in a margin.
 */
export const roomWithout = (room: number, share: number): number => Math.floor(room * (1 - share) * 64) / 64;

/** The text with the least room to spare: which, the room it has in pixels, and the share of it that is left over. */
export type Tightest = { text: string; room: number; spare: number };

/** How much more room is taken each time: what {@link tightestOf} says is short by less than this. */
export const STEP = 0.005;

/**
 * Of the texts of the keys in `page`, the one that is cut or split first as they all lose room, by
 * `cutTextsIn` and `splitWordsIn`. All of them have to be whole with the room they have. Nothing if
 * they all have `share` of it to spare.
 */
export async function tightestOf(page: Locator, share = 1): Promise<Tightest | undefined> {
  try {
    for (let step = 1; step * STEP <= share; step += 1) {
      const rooms = await page.evaluate(takeRoomIn, step * STEP);
      const split = (await page.evaluate(splitWordsIn)).map((word) => word.slice(word.indexOf("(") + 1, -1));
      const [text] = [...split, ...(await page.evaluate(cutTextsIn))];
      if (text !== undefined) return { text, room: rooms[text], spare: (step - 1) * STEP };
    }
    if (share < 1) return undefined;
    throw new Error("No text of the page is ever cut: its keys say nothing, or this does not see it.");
  } finally {
    await page.evaluate(takeRoomIn, 0);
  }
}
