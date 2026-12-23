import { expect, type Page, test } from "@playwright/test";

import defaultTheme from "../src/testing/fixtures/themes/default.json" with { type: "json" };
import { app, game, installFakeBackend } from "./fakeBackend";
import { box } from "./gestures";

/** `markup` as Rust sends an SVG: `data:image/svg+xml;base64,…`. */
const svgUri = (markup: string) => `data:image/svg+xml;base64,${btoa(markup)}`;

/**
 * Vertical stripes 4px wide, red and blue, as large as the 900×300 window, so
 * the panel's `background-size: cover` draws them pixel for pixel.
 */
const STRIPES = svgUri(
  [
    '<svg xmlns="http://www.w3.org/2000/svg" width="900" height="300">',
    '<rect width="900" height="300" fill="#0000ff"/>',
    ...Array.from({ length: 113 }, (_, i) => `<rect x="${i * 8}" width="4" height="300" fill="#ff0000"/>`),
    "</svg>",
  ].join(""),
);

/** The red, green and blue of each pixel of `png`, a screenshot, read in a blank page of its own. */
async function pixelsOf(page: Page, png: string): Promise<[number, number, number][]> {
  const probe = await page.context().newPage();
  try {
    return await probe.evaluate(async (base64) => {
      const image = new Image();
      image.src = `data:image/png;base64,${base64}`;
      await image.decode();
      const canvas = document.createElement("canvas");
      canvas.width = image.width;
      canvas.height = image.height;
      const context = canvas.getContext("2d");
      if (!context) throw new Error("no 2d context");
      context.drawImage(image, 0, 0);
      const data = context.getImageData(0, 0, image.width, image.height).data;
      const pixels: [number, number, number][] = [];
      for (let i = 0; i < data.length; i += 4) pixels.push([data[i], data[i + 1], data[i + 2]]);
      return pixels;
    }, png);
  } finally {
    await probe.close();
  }
}

/**
 * The share of pixels of `png` that are pure red or pure blue: the stripes as
 * drawn. A blur mixes them into purples.
 */
async function pureShare(page: Page, png: string): Promise<number> {
  const pixels = await pixelsOf(page, png);
  const pure = pixels.filter(([r, g, b]) => (r > 240 && g < 15 && b < 15) || (b > 240 && r < 15 && g < 15));
  return pure.length / pixels.length;
}

/**
 * The share of pure stripe pixels under the key `Glass`, a fully clear key
 * over the striped panel background, with the theme's blur at `blur`. The
 * band is inside the key, clear of its border and its label.
 */
async function pureUnderTheKey(page: Page, blur: string): Promise<number> {
  await installFakeBackend(page, {
    pages: [[{ ...game("glass", "Glass", 0, 0), style: { "--plinth-color-button-background-rest": "#0b102000" } }]],
    images: { t1i0: STRIPES },
    panelBackgroundId: "t1i0",
    theme: { ...defaultTheme.vars, "--plinth-size-button-backdrop-blur": blur },
  });
  await page.goto("/");
  const key = page.getByRole("button", { name: "Glass" });
  await expect(key).toBeVisible();
  await expect(page.locator(".panel")).toHaveCSS("background-image", `url("${STRIPES}")`);
  const area = await box(key);
  const clip = { x: area.x + 20, y: area.y + 20, width: area.width - 40, height: 20 };
  // The page fades in, and nothing is blurred until it is still: read until
  // two screenshots in a row agree.
  let last = -1;
  for (let attempt = 0; attempt < 20; attempt++) {
    const shot = await page.screenshot({ clip, animations: "disabled" });
    const share = await pureShare(page, shot.toString("base64"));
    if (share === last) return share;
    last = share;
    await page.waitForTimeout(100);
  }
  return last;
}

test("the glass blurs the panel background under a key", async ({ page, context }) => {
  // With the blur at 14px, the stripes under the key mix into purples.
  expect(await pureUnderTheKey(page, "14px")).toBeLessThan(0.05);
  // The control, in a page of its own: the same key with the blur at 0 lets
  // the stripes through.
  const still = await context.newPage();
  expect(await pureUnderTheKey(still, "0px")).toBeGreaterThan(0.8);
  await still.close();
});

test("the button above Quit casts no shadow or halo on it", async ({ page }) => {
  // Every other button blurs what is behind it, even at 0px, and so is
  // painted on a layer of its own: Quit too, or the red shadow and halo of
  // the button above would tint its top.
  await installFakeBackend(page, {
    sidebar: [app("lock", "Lock", "toggle_lock", 0), app("quit", "Quit", "quit", 1)],
    theme: {
      ...defaultTheme.vars,
      "--plinth-color-button-shadow": "#ff0000cc",
      "--plinth-color-button-halo-rest": "#ff0000cc",
    },
  });
  await page.goto("/");
  const quit = page.getByRole("button", { name: "Quit" });
  await expect(quit).toBeVisible();
  const area = await box(quit);
  // A band at the top of Quit, inside its border, clear of its corners and
  // its label, where the shadow of the lock, 4px down and blurred over 12px,
  // reaches across the gap.
  const clip = { x: area.x + 14, y: area.y + 2, width: area.width - 28, height: 6 };
  const pixels = await pixelsOf(page, (await page.screenshot({ clip, animations: "disabled" })).toString("base64"));
  const quitBackground = defaultTheme.vars["--plinth-color-quit-background"];
  const [r, g, b] = [1, 3, 5].map((i) => parseInt(quitBackground.slice(i, i + 2), 16));
  const furthest = Math.max(...pixels.map(([pr, pg, pb]) => Math.max(Math.abs(pr - r), Math.abs(pg - g), Math.abs(pb - b))));
  // Quit's own background, to within rounding.
  expect(furthest).toBeLessThanOrEqual(2);
});
