import { expect, type Page, test } from "@playwright/test";

import { cutWords } from "./cutWords";
import { drawnWrong } from "./drawnWrong";
import { calls, emitSettingsRoom } from "./fakeBackend";
import { wrappedIn } from "./wrapped";

export type Size = { width: number; height: number };

/** The size Plinth settings open with: `settings_window_spec` in crates/plinth-tauri/src/window.rs. */
export const OPENED: Size = { width: 1040, height: 660 };
/** What a small laptop leaves it, without the frame of the window. */
export const SMALL: Size = { width: 1008, height: 560 };
/** The room of a display of 2560 × 1440, without its taskbar nor the frame of the window. */
export const ROOMY: Size = { width: 2544, height: 1361 };

/** The sizes the page asked its window to have, in order: `fit_settings_window`. */
export const sizesAsked = async (page: Page): Promise<Size[]> =>
  (await calls(page)).filter(({ cmd }) => cmd === "fit_settings_window").map(({ args }) => args as Size);

/** The windows that grow: their room, the size Plinth last gave them, and the one they had as the section in sight was come to. */
const windows = new WeakMap<Page, { room: Size; given: Size; before: Size; changing: Promise<void>; isHeld: boolean }>();

/**
 * Gives `page` a window as Rust does: it grows both ways to what the page asks for, as `grown_size` says, up to
 * `room`, unless another gave it its size (`resizeByHand`). Before the page is opened. A page without it keeps its size.
 */
export async function giveWindow(page: Page, { opened = OPENED, room = ROOMY }: { opened?: Size; room?: Size } = {}): Promise<void> {
  await page.setViewportSize(opened);
  // Another window in the same page: what listens is there.
  const last = windows.get(page);
  if (last) return void Object.assign(last, { room, given: opened, before: opened });
  const its = { room, given: opened, before: opened, changing: Promise.resolve(), isHeld: false };
  windows.set(page, its);
  await page.exposeFunction("plinthFitWindow", ({ width = 0, height = 0 }: Partial<Size>) => {
    const now = page.viewportSize()!;
    if (its.isHeld) return;
    if (now.width !== its.given.width || now.height !== its.given.height) return;
    const grown = {
      width: Math.max(now.width, Math.min(Math.ceil(width), its.room.width)),
      height: Math.max(now.height, Math.min(Math.ceil(height), its.room.height)),
    };
    if (grown.width === now.width && grown.height === now.height) return;
    its.given = grown;
    its.changing = page.setViewportSize(grown);
  });
}

/**
 * What comes from now on is of another section: the size the window has is of what was in it before, which it keeps, so
 * `expectFits` does not take it for what this one asks for.
 */
export async function leaveSection(page: Page): Promise<void> {
  await settled(page);
  const its = windows.get(page);
  if (its) its.before = its.given;
}

/** Gives the window another size, as the user does: from then on it is theirs. */
export async function resizeByHand(page: Page, size: Size): Promise<void> {
  const its = windows.get(page);
  // What the page asks for meanwhile is of the size it had: it is not to take this one away before it is seen.
  if (its) its.isHeld = true;
  await its?.changing;
  await page.setViewportSize(size);
  await page.waitForFunction(({ width, height }) => innerWidth === width && innerHeight === height, size, { timeout: 10_000 });
  await page.evaluate(() => new Promise((done) => requestAnimationFrame(() => requestAnimationFrame(done))));
  if (its) its.isHeld = false;
}

/**
 * Until what was last done has been painted, and the window has the size that asks for: the page asks for it by the
 * fourth picture after the last thing that changed in it.
 */
export async function settled(page: Page): Promise<void> {
  for (let { length: before } = await sizesAsked(page); ; ) {
    await page.evaluate(async () => {
      await document.fonts.ready;
      for (let picture = 0; picture < 4; picture += 1) await new Promise((done) => requestAnimationFrame(done));
    });
    await windows.get(page)?.changing;
    const { length } = await sizesAsked(page);
    if (length === before) return;
    before = length;
  }
}

/** Leaves the field that is being written in, if there is one: until then the window waits. */
export async function endWriting(page: Page): Promise<void> {
  await page.evaluate(() => {
    const field = document.activeElement;
    if (field instanceof HTMLInputElement || field instanceof HTMLTextAreaElement) field.blur();
  });
  await settled(page);
}

/** The size the window has now. */
export const sizeOf = (page: Page): Promise<Size> => page.evaluate(() => ({ width: innerWidth, height: innerHeight }));

/**
 * What of the window is not reached: a control or a text that is not whole on screen though everything around it is
 * scrolled to it, or that is under something else. What ends in an ellipsis is whole in its title. It runs in the page,
 * and leaves what scrolls where it was.
 */
export function unreached(): string[] {
  const CONTROLS = "button, input, select, textarea, [role=treeitem]";
  const top = document.querySelector("dialog[open]") ?? document.querySelector("main")!;
  const all = [...top.querySelectorAll<HTMLElement>("*")];
  const scrolled = [...all, top].filter(({ scrollTop, scrollLeft }) => scrollTop || scrollLeft).map((one) => [one, one.scrollTop, one.scrollLeft] as const);
  const isLeaf = (one: HTMLElement) => [...one.childNodes].some((node) => node.nodeType === Node.TEXT_NODE && node.textContent?.trim());
  const lost: string[] = [];
  for (const one of all) {
    if (!(one.matches(CONTROLS) || isLeaf(one)) || one.closest("option, .plinth-visually-hidden, .panel-miniature, .editor-panel")) continue;
    const { width, height } = one.getBoundingClientRect();
    if (width <= 1 || height <= 1 || !one.checkVisibility({ visibilityProperty: true })) continue;
    const name = `${one.className || one.tagName.toLowerCase()} «${(one.getAttribute("aria-label") ?? one.textContent ?? "").trim().slice(0, 60)}»`;
    one.scrollIntoView({ block: "center", inline: "center" });
    const box = one.getBoundingClientRect();
    const limits = [new DOMRect(0, 0, innerWidth, innerHeight)];
    for (let around = one.parentElement; around !== null && around !== document.documentElement; around = around.parentElement) {
      if (getComputedStyle(around).overflow !== "visible") limits.push(around.getBoundingClientRect());
      if (around === top) break;
    }
    const tallest = Math.min(...limits.map((limit) => limit.height));
    // A name of the user can be wider than the row of the pages, which is scrolled over it.
    const isWider = one.closest(".editor__tabs") !== null && box.width > Math.min(...limits.map((limit) => limit.width));
    const isWhole = limits.every(
      (limit) =>
        (isWider || (box.left >= limit.left - 1 && box.right <= limit.right + 1)) &&
        // What is taller than what it is seen through is read by scrolling it.
        (box.height > tallest || (box.top >= limit.top - 2 && box.bottom <= limit.bottom + 2)),
    );
    if (!isWhole) lost.push(`${name} is out of what holds it`);
    else if (one.matches(CONTROLS) && box.height <= tallest) {
      const at = document.elementFromPoint(box.left + box.width / 2, box.top + box.height / 2);
      if (at !== null && !one.contains(at) && !at.contains(one) && !(one as HTMLInputElement).labels?.[0]?.contains(at)) lost.push(`${name} is under ${at.className || at.tagName}`);
    }
  }
  for (const one of [...all, top]) one.scrollTo(0, 0);
  for (const [one, down, across] of scrolled) one.scrollTo(across, down);
  return [...new Set(lost)];
}

/**
 * The letters of Windows can be a 4 % wider than those of this computer: a letter is as wide as it is tall in some
 * alphabets, and half of it in the rest. From before the page is opened, for the window to be asked for with them.
 */
export async function widenLetters(page: Page, tag: string): Promise<void> {
  await page.addInitScript((wider) => {
    document.addEventListener("DOMContentLoaded", () => {
      const style = document.createElement("style");
      style.textContent = wider;
      document.head.append(style);
    });
  }, widerIn(tag));
}

const widerIn = (tag: string): string => `* { letter-spacing: ${["ja", "ko", "zh-Hans"].includes(tag) ? "0.04em" : "0.02em"} !important; }`;

/**
 * The letters of `widenLetters` in a page that is open, with all there is in it as it is. The window is asked for again with
 * them, and what `expectFits` says then is of what they take over the ones before.
 */
export async function widenNow(page: Page, tag: string): Promise<void> {
  await leaveSection(page);
  await page.addStyleTag({ content: widerIn(tag) });
  await emitSettingsRoom(page);
  await settled(page);
}

/** What is wrong with the window as it is: what is cut, or scrolls and is no list, and what goes on in another line. */
const wrongNow = async (page: Page): Promise<string[]> => [
  ...(await page.evaluate(drawnWrong)),
  ...(await page.locator("main").evaluate(wrappedIn)).map((text) => `«${text}» goes on in another line`),
  ...(await cutWords(page)).map((text) => `«${text}» is of Plinth, and is cut`),
];

/**
 * Checks that the window of `giveWindow` has the size that what is in it needs: with it nothing is cut, scrolls or goes on in
 * another line, and with a little less, either way it has grown for it, something does. And that all of it is reached, scrolling, where it
 * cannot be so large: at the size it opens with and at that of a small display, unless `isReached` says it is looked at
 * elsewhere. Leaves it as it was, and gives its size.
 */
export async function expectFits(page: Page, what: string, isReached = true): Promise<Size> {
  const LESS = 8;
  await endWriting(page);
  const size = await sizeOf(page);
  expect.soft(await wrongNow(page), `${what}, at ${size.width} × ${size.height}`).toEqual([]);
  for (const side of ["width", "height"] as const) {
    if (size[side] === (windows.get(page)?.before ?? OPENED)[side]) continue;
    await resizeByHand(page, { ...size, [side]: size[side] - LESS });
    expect.soft((await wrongNow(page)).length, `${what}: with a ${side} of ${LESS} px less than ${size[side]} something is wrong`).toBeGreaterThan(0);
  }
  for (const less of isReached ? [OPENED, SMALL] : []) {
    await resizeByHand(page, less);
    expect.soft(await page.evaluate(unreached), `${what}: not reached at ${less.width} × ${less.height}`).toEqual([]);
    expect.soft(await cutWords(page), `${what}: cut at ${less.width} × ${less.height}`).toEqual([]);
    const across = await page.evaluate(() => Math.max(...[document.documentElement, ...document.querySelectorAll("main, main *, dialog[open]")]
      .filter((one) => !one.matches("input, select, .editor__tabs, .panel-miniature *, .editor-panel *") && ["auto", "scroll"].includes(getComputedStyle(one).overflowX))
      .map((one) => one.scrollWidth - one.clientWidth)));
    expect.soft(across, `${what}: scrolls across at ${less.width} × ${less.height}`).toBeLessThanOrEqual(0);
  }
  await resizeByHand(page, size);
  test.info().annotations.push({ type: "size", description: `${what}: ${size.width} × ${size.height}` });
  return size;
}
