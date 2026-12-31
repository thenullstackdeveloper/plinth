import { expect } from "@playwright/test";

import { wrappedIn } from "../wrapped.ts";
import { settingsWindow, windowSize } from "./windows.mjs";

/**
 * How the window of the settings is in its display, in CSS pixels: the size of its page, `inner`; the `room` for it, that of
 * the display without its taskbar and the frame of the window; what of it is `out` of there, if anything; and its `middle`.
 */
export async function placeOf({ settingsPage: settings, child }) {
  const box = await windowSize(await settingsWindow(child.pid));
  return settings.evaluate(({ x, y, width, height }) => {
    const [scale, { availLeft, availTop, availWidth, availHeight }] = [devicePixelRatio, screen];
    const [left, top, wide, tall] = [x, y, width, height].map((physical) => physical / scale);
    return {
      inner: { width: innerWidth, height: innerHeight },
      room: { width: availWidth - (wide - innerWidth), height: availHeight - (tall - innerHeight) },
      out: Math.max(0, availLeft - left, availTop - top, left + wide - availLeft - availWidth, top + tall - availTop - availHeight),
      middle: { x: left + wide / 2, y: top + tall / 2 },
    };
  }, box);
}

/** The texts of the settings that go on in another line and are for one, as `wrappedIn` says. */
export const wrapped = (settings) => settings.locator("main").evaluate(wrappedIn);

/** Until the window has stopped growing: twice the same size, a while apart. */
export async function atRest(plinth) {
  let last = "";
  await expect(async () => {
    const now = JSON.stringify((await placeOf(plinth)).inner);
    const same = now === last;
    last = now;
    expect(same).toBe(true);
  }).toPass({ timeout: 15_000, intervals: [400] });
  return placeOf(plinth);
}
