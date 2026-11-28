import { expect, test } from "@playwright/test";

import { calls, emitTemplateError, installFakeBackend } from "./fakeBackend";

const message = "components `a` and `b` share a cell on page 0";

test.beforeEach(async ({ page }) => {
  await installFakeBackend(page);
});

test("an invalid template's reason shows on the panel and Close dismisses it", async ({ page }) => {
  await page.goto("/");
  await expect(page.getByRole("button", { name: "World map" })).toBeVisible();

  await emitTemplateError(page, { name: "broken", message });

  const alert = page.getByRole("alert");
  await expect(alert).toContainText("`broken` did not load");
  await expect(alert).toContainText(message);
  // The panel keeps its template: the page's buttons are still there.
  await expect(page.getByRole("button", { name: "World map" })).toBeVisible();
  await expect(page.getByRole("button", { name: "Character" })).toBeVisible();

  await alert.getByRole("button", { name: "Close" }).click();
  await expect(page.getByRole("alert")).toHaveCount(0);
  await expect(page.getByRole("button", { name: "World map" })).toBeVisible();
});

test("a template error does not reload the panel", async ({ page }) => {
  await page.goto("/");
  await expect(page.getByRole("button", { name: "World map" })).toBeVisible();
  const reloads = async () =>
    (await calls(page)).filter((c) => c.cmd === "render_state" || c.cmd === "template_images").length;
  const before = await reloads();

  await emitTemplateError(page, { name: "broken", message });
  await expect(page.getByRole("alert")).toContainText("`broken` did not load");

  expect(await reloads()).toBe(before);
});
