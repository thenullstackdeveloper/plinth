// @ts-expect-error The project has no types of Node, and only what is read from the disk here needs them.
import { readFileSync } from "node:fs";

import { expect, type Page, test } from "@playwright/test";

// @ts-expect-error The script that draws them is plain JavaScript.
import { SETTINGS_PICTURE } from "../scripts/settings-picture.mjs";
import { installFakeBackend, TEN_LANGUAGES } from "./fakeBackend";

/**
 * The pictures of the guides, `docs/images/`, which `scripts/doc-pictures.mjs` draws: that they show what there is now. They are
 * drawn by hand, with the letters of another computer, so only what does not depend on them is looked at. What they weigh and
 * how large they are is in `scripts/docs.test.mjs`.
 */

type Box = { x: number; y: number; width: number; height: number };

/** The red, green and blue of each pixel of `box` of the picture `name`, which is drawn at twice its size. */
async function pixelsOf(page: Page, name: string, box: Box): Promise<number[][]> {
  const file = readFileSync(new URL(`../../docs/images/${name}`, import.meta.url)).toString("base64");
  return page.evaluate(
    async ([base64, { x, y, width, height }]) => {
      const image = new Image();
      image.src = `data:image/png;base64,${base64}`;
      await image.decode();
      const canvas = Object.assign(document.createElement("canvas"), { width: image.width, height: image.height });
      const context = canvas.getContext("2d")!;
      context.drawImage(image, 0, 0);
      const { data } = context.getImageData(Math.round(2 * x), Math.round(2 * y), Math.round(2 * width), Math.round(2 * height));
      return Array.from({ length: data.length / 4 }, (_, at) => [...data.slice(at * 4, at * 4 + 3)]);
    },
    [file, box] as const,
  );
}

/** How much the lightest and the darkest of `pixels` are apart, of 255: nothing where nothing is written. */
const contrastOf = (pixels: number[][]) => {
  const light = pixels.map(([r, g, b]) => 0.2126 * r + 0.7152 * g + 0.0722 * b);
  return light.reduce((most, one) => Math.max(most, one), 0) - light.reduce((least, one) => Math.min(least, one), 255);
};

test("the picture of the settings has every entry of their menu", async ({ page }) => {
  await page.setViewportSize(SETTINGS_PICTURE);
  await installFakeBackend(page, { language: { offered: TEN_LANGUAGES, system: "en" } });
  await page.goto("/?lang=en#settings");
  const entries = page.locator(".settings-window__menu button");
  await expect(entries).toHaveText(["Panel", "Templates", "Buttons", "Applications", "Plugins"]);
  for (const entry of await entries.all()) {
    const { x, y, width, height } = (await entry.boundingBox())!;
    // The middle of it, where its name is, without the edges of the one that is open.
    const middle = { x: x + 4, y: y + height / 4, width: width - 8, height: height / 2 };
    expect(contrastOf(await pixelsOf(page, "settings.png", middle)), (await entry.textContent()) ?? "").toBeGreaterThan(80);
  }
});

test("the picture of the panel has the two radars of Night Shift", async ({ page }) => {
  await page.goto("about:blank");
  // The last column of the eight, at the left of the sidebar, in the upper half: one over the other.
  for (const [name, top] of [["CPU", 0], ["RAM", 75]] as const) {
    const pixels = await pixelsOf(page, "desktop.png", { x: 705, y: top + 10, width: 90, height: 55 });
    const green = pixels.filter(([r, g, b]) => g > r + 12 && g > b + 8).length / pixels.length;
    expect(green, `${name}: how much of it is green`).toBeGreaterThan(0.5);
  }
});
