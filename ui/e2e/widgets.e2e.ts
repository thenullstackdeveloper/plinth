import { expect, test } from "@playwright/test";

import { calls, emitReadings, game, installFakeBackend, readout } from "./fakeBackend";

test.beforeEach(async ({ page }) => {
  await installFakeBackend(page, {
    pages: [[readout("clock", "13:05", 0, 0), game("volume_up", "Volume up", 0, 1)], [game("browser", "Browser", 0, 0)]],
  });
});

test("a clock shows its new time when its reading changes, without the images again", async ({ page }) => {
  await page.goto("/");
  const clock = page.getByRole("img", { name: "13:05" });
  await expect(clock).toBeVisible();
  await expect(page.getByRole("button", { name: "13:05" })).toHaveCount(0);
  const asked = async (cmd: string) => (await calls(page)).filter((c) => c.cmd === cmd).length;
  const images = await asked("template_images");

  await emitReadings(page, { clock: "13:06" });

  await expect(page.getByRole("img", { name: "13:06" })).toBeVisible();
  await expect(page.getByRole("img", { name: "13:05" })).toHaveCount(0);
  expect(await asked("template_images")).toBe(images);
  // Its neighbour is a button as before, and nothing was pressed.
  await expect(page.getByRole("button", { name: "Volume up" })).toBeVisible();
  expect(await asked("press")).toBe(0);
});

test("a tap on a clock presses nothing", async ({ page }) => {
  await page.goto("/");
  const clock = page.getByRole("img", { name: "13:05" });
  await expect(clock).toBeVisible();
  // The pointer goes through it, to the page under it.
  const box = await clock.boundingBox();
  if (box === null) throw new Error("the clock has no box");
  await page.mouse.click(box.x + box.width / 2, box.y + box.height / 2);
  await page.keyboard.press("Enter");

  expect((await calls(page)).filter((c) => c.cmd === "press")).toEqual([]);
  await expect(clock).toBeVisible();
});
