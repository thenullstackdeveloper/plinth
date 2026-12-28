import { expect, type Page, test } from "@playwright/test";

import { FOLDERS_TEMPLATE, installFakeBackend, viewKey } from "./fakeBackend";
import { type Frame, readFrames, startFrames } from "./frames";
import { blankPoint, swipe } from "./gestures";

/** Longer than `motion.page-transition.duration` of the default theme, 200 ms: the change has ended. */
const SETTLE_MS = 400;
const SWIPE_RIGHT = 400;

/** The panel on the template `folders` of the contract, its first page on screen. */
async function openPanel(page: Page): Promise<void> {
  await installFakeBackend(page, FOLDERS_TEMPLATE);
  await page.goto("/");
  await expect(page.getByRole("button", { name: "Volume up" })).toBeVisible();
  // One page on screen: nothing left of the first render.
  await expect(page.locator(".page-slide")).toHaveCount(1);
}

/** The scales, frame by frame from the `pointerup` on, of the slide showing the button `label`. */
function scalesOf(frames: Frame[], upAt: number, label: string): number[] {
  return frames
    .filter((f) => f.t >= upAt)
    .flatMap((f) => f.slides.filter((s) => s.labels.includes(label)).map((s) => s.scale));
}

test("a folder opens with a zoom and back closes it", async ({ page }) => {
  await openPanel(page);

  // Open: the folder's page grows from under 1 to 1…
  await startFrames(page);
  await page.getByRole("button", { name: "Tools" }).click();
  await expect(page.getByRole("button", { name: "Ready" })).toBeVisible();
  await page.waitForTimeout(SETTLE_MS);
  const opening = await readFrames(page);
  const entering = scalesOf(opening.frames, opening.upAt, "Ready");
  expect(Math.min(...entering)).toBeLessThan(1);
  expect(entering.at(-1)).toBe(1);
  await expect(page.locator(".page-slide")).toHaveCount(1);
  expect(await viewKey(page)).toBe("tools/p0");

  // …and back: the folder's page shrinks under 1 as it leaves, and the root's comes back.
  await startFrames(page);
  await page.getByRole("button", { name: "Back" }).click();
  await expect(page.getByRole("button", { name: "Volume up" })).toBeVisible();
  await page.waitForTimeout(SETTLE_MS);
  const closing = await readFrames(page);
  expect(Math.min(...scalesOf(closing.frames, closing.upAt, "Ready"))).toBeLessThan(1);
  expect(scalesOf(closing.frames, closing.upAt, "Volume up").at(-1)).toBe(1);
  await expect(page.locator(".page-slide")).toHaveCount(1);
  expect(await viewKey(page)).toBe("root/world");
});

test("swiping back on a folder's first page closes it", async ({ page }) => {
  await openPanel(page);
  await page.getByRole("button", { name: "Tools" }).click();
  await expect(page.getByRole("button", { name: "Ready" })).toBeVisible();
  await expect(page.locator(".page-slide")).toHaveCount(1);
  expect(await viewKey(page)).toBe("tools/p0");

  await swipe(page, await blankPoint(page), SWIPE_RIGHT);
  await expect(page.getByRole("button", { name: "Volume up" })).toBeVisible();
  await expect(page.getByRole("button", { name: "Ready" })).toHaveCount(0);
  expect(await viewKey(page)).toBe("root/world");
});

/** The sidebar's strip, which shows where the view on screen sits. */
function strip(page: Page) {
  return page.locator(".sidebar-indicator");
}

test("the strip follows the folders", async ({ page }) => {
  await openPanel(page);
  // At the root, one dot per page.
  await expect(strip(page).locator(".sidebar-indicator__dot")).toHaveCount(3);

  // `tools` has a name and one page, named `Calls`: no counter.
  await page.getByRole("button", { name: "Tools" }).click();
  await expect(page.getByRole("button", { name: "Ready" })).toBeVisible();
  await expect(strip(page)).toHaveText("Tools");
  await expect(page.getByRole("img", { name: "Folder Tools: Calls", exact: true })).toBeVisible();

  // `marks` has no name: its id shows. Two pages, the first on screen.
  await page.getByRole("button", { name: "Marks" }).click();
  await expect(page.getByRole("button", { name: "Mark 1" })).toBeVisible();
  await expect(page.getByRole("img", { name: "Folder Tools › marks, page 1 of 2", exact: true })).toBeVisible();
  await expect(strip(page)).toHaveText(/marks · 1\/2$/);

  // A swipe to its second page.
  await expect(page.locator(".page-slide")).toHaveCount(1);
  await swipe(page, await blankPoint(page), -SWIPE_RIGHT);
  await expect(page.getByRole("button", { name: "Mark 2" })).toBeVisible();
  await expect(strip(page)).toHaveText(/· 2\/2$/);

  // Home, once the first page has left: back at the root, its dots again.
  await expect(page.locator(".page-slide")).toHaveCount(1);
  await page.getByRole("button", { name: "Home" }).click();
  await expect(page.getByRole("button", { name: "Volume up" })).toBeVisible();
  await expect(strip(page).locator(".sidebar-indicator__dot")).toHaveCount(3);
  await expect(strip(page)).toHaveText("");
});
