import { expect, type Locator, type Page, test } from "@playwright/test";

import { app, game, installFakeBackend } from "./fakeBackend";
import { blankPoint, box, swipe } from "./gestures";

/** An icon Plinth brings, as Rust sends a named one: an SVG stroked in `currentColor`, here a cross. */
const NAMED_ICON = `data:image/svg+xml;base64,${btoa(
  '<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><path d="M4 4 20 20M20 4 4 20"/></svg>',
)}`;

/** A 4 × 4 PNG drawn by Chromium on the blank page the test starts on: an icon from a file. */
async function drawnPng(page: Page): Promise<string> {
  return page.evaluate(() => {
    const canvas = document.createElement("canvas");
    canvas.width = 4;
    canvas.height = 4;
    const context = canvas.getContext("2d");
    if (!context) throw new Error("no 2d context");
    context.fillStyle = "#c0392b";
    context.fillRect(0, 0, 4, 4);
    return canvas.toDataURL("image/png");
  });
}

/** Records every `securitypolicyviolation` from before the page's first script runs. */
async function recordViolations(page: Page): Promise<void> {
  await page.addInitScript(() => {
    const seen: string[] = [];
    (window as unknown as { __plinthViolations: string[] }).__plinthViolations = seen;
    document.addEventListener("securitypolicyviolation", (event) => seen.push(event.effectiveDirective), true);
  });
}

/** The violations so far, once the reports already queued have been dispatched. */
async function violations(page: Page): Promise<string[]> {
  await page.evaluate(() => new Promise((done) => requestAnimationFrame(() => setTimeout(done, 0))));
  return page.evaluate(() => (window as unknown as { __plinthViolations: string[] }).__plinthViolations);
}

/** What Chromium paints the mask of `button` with: its image, its colour, and the button's text colour. */
async function maskOf(button: Locator): Promise<{ image: string; colour: string; text: string }> {
  const mask = button.locator("span.plinth-button__icon > span.plinth-button__icon--mask");
  await expect(mask).toHaveCount(1);
  return mask.evaluate((el) => ({
    image: getComputedStyle(el).maskImage,
    colour: getComputedStyle(el).backgroundColor,
    text: getComputedStyle(el.parentElement as HTMLElement).color,
  }));
}

test("a named icon is drawn in the colour of its button's text", async ({ page }) => {
  const file = await drawnPng(page);
  await recordViolations(page);
  await installFakeBackend(page, {
    pages: [
      [
        {
          ...game("fireball", "Fireball", 0, 0),
          iconId: "t1i0",
          iconMask: true,
          // The text red, and the icon with it, as Rust sends a `style` that gives only the text.
          style: {
            "--plinth-color-button-text-rest": "#ff0000",
            "--plinth-color-button-icon-rest": "#ff0000",
            "--plinth-color-button-background-rest": "#000000",
          },
        },
        { ...game("frostbolt", "Frostbolt", 0, 1), iconId: "t1i1" },
      ],
    ],
    sidebar: [
      { ...app("lock", "Lock", "toggle_lock", 0), iconId: "t1i0", iconMask: true },
      app("switch_side", "Switch side", "switch_sidebar", 1),
      app("quit", "Quit", "quit", 2),
    ],
    images: { t1i0: NAMED_ICON, t1i1: file },
  });
  await page.goto("/");

  // The button whose `style` makes its text red paints its icon red, as a mask of the icon's URI.
  const fireball = page.getByRole("button", { name: "Fireball" });
  await expect(fireball).toBeVisible();
  expect(await maskOf(fireball)).toEqual({ image: `url("${NAMED_ICON}")`, colour: "rgb(255, 0, 0)", text: "rgb(255, 0, 0)" });
  await expect(fireball.locator("img")).toHaveCount(0);

  // An icon from a file is still an <img>, and its box is the mask's.
  const frostbolt = page.getByRole("button", { name: "Frostbolt" });
  const image = frostbolt.locator("img.plinth-button__icon");
  await expect.poll(() => image.evaluate((img: HTMLImageElement) => img.naturalWidth)).toBe(4);
  await expect(frostbolt.locator(".plinth-button__icon--mask")).toHaveCount(0);
  const [maskBox, imageBox] = [await box(fireball.locator(".plinth-button__icon")), await box(image)];
  expect(maskBox.width).toBeGreaterThan(0);
  expect(maskBox.width).toBeCloseTo(imageBox.width, 1);
  expect(maskBox.height).toBeCloseTo(imageBox.height, 1);

  // The lock in the sidebar: the resting text colour, then the toggled one once it is locked.
  const resting = await maskOf(page.getByRole("button", { name: "Lock" }));
  expect(resting.colour).toBe("rgb(230, 232, 240)");
  expect(resting.colour).toBe(resting.text);
  await page.getByRole("button", { name: "Lock" }).click();
  const unlock = page.getByRole("button", { name: "Unlock" });
  await expect(unlock).toHaveAttribute("aria-pressed", "true");
  // `color.button.icon.toggled`, #15161e, the colour of the toggled text too.
  await expect.poll(async () => (await maskOf(unlock)).colour).toBe("rgb(21, 22, 30)");
  expect((await maskOf(unlock)).text).toBe("rgb(21, 22, 30)");

  expect(await violations(page)).toEqual([]);
});

test("the button of the contract draws its named icon", async ({ page }) => {
  await recordViolations(page);
  // The demo of the contract: `Talents`, on its third page, names `lucide:swords`, its image `t1i0`.
  await installFakeBackend(page, { images: { t1i0: NAMED_ICON } });
  await page.goto("/");
  await expect(page.getByRole("button", { name: "World map" })).toBeVisible();
  await swipe(page, await blankPoint(page), -400);
  await expect(page.getByRole("button", { name: "Bags" })).toBeVisible();
  // Once the first page has gone, the next swipe.
  await expect(page.getByRole("button", { name: "World map" })).toHaveCount(0);
  await swipe(page, await blankPoint(page), -400);
  const talents = page.getByRole("button", { name: "Talents" });
  await expect(talents).toBeVisible();
  const mask = await maskOf(talents);
  expect(mask.image).toBe(`url("${NAMED_ICON}")`);
  expect(mask.colour).toBe(mask.text);
  // The button beside it has no icon.
  await expect(page.getByRole("button", { name: "Quest log" }).locator(".plinth-button__icon")).toHaveCount(0);

  expect(await violations(page)).toEqual([]);
});
