import { expect, test } from "@playwright/test";

import { calls, emitTemplateError, installFakeBackend } from "./fakeBackend";

const message = "components `a` and `b` share a cell on page 0";
const broken = { name: "broken", message };
const launchers = { name: "launchers.json", message: "launchers.json is not valid: expected value at line 1 column 1" };

test("an invalid template's reason shows on the panel and Close dismisses it", async ({ page }) => {
  await installFakeBackend(page);
  await page.goto("/");
  await expect(page.getByRole("button", { name: "Volume up" })).toBeVisible();

  await emitTemplateError(page, broken);

  const alert = page.getByRole("alert");
  await expect(alert).toContainText("`broken` did not load");
  await expect(alert).toContainText(message);
  // The panel keeps its template: the page's buttons are still there.
  await expect(page.getByRole("button", { name: "Volume up" })).toBeVisible();
  await expect(page.getByRole("button", { name: "Volume down" })).toBeVisible();

  await alert.getByRole("button", { name: "Close" }).click();
  await expect(page.getByRole("alert")).toHaveCount(0);
  await expect(page.getByRole("button", { name: "Volume up" })).toBeVisible();
});

test("a template error does not reload the panel", async ({ page }) => {
  await installFakeBackend(page);
  await page.goto("/");
  await expect(page.getByRole("button", { name: "Volume up" })).toBeVisible();
  const reloads = async () =>
    (await calls(page)).filter((c) => c.cmd === "render_state" || c.cmd === "template_images").length;
  const before = await reloads();

  await emitTemplateError(page, broken);
  await expect(page.getByRole("alert")).toContainText("`broken` did not load");

  expect(await reloads()).toBe(before);
});

test("what did not load at the start is told one card after another, and then the panel works", async ({ page }) => {
  await installFakeBackend(page, { startupErrors: [broken, launchers] });
  await page.goto("/");

  // One card at a time: a second `alert` would fail these.
  const alert = page.getByRole("alert");
  await expect(alert).toContainText("`broken` did not load");
  await expect(alert).toContainText(message);
  await alert.getByRole("button", { name: "Close" }).click();
  await expect(alert).toContainText("`launchers.json` did not load");
  await expect(alert).toContainText(launchers.message);
  await alert.getByRole("button", { name: "Close" }).click();
  await expect(alert).toHaveCount(0);

  // Nothing is left over the panel: its buttons press.
  await page.getByRole("button", { name: "Volume up" }).click();
  await expect.poll(async () => (await calls(page)).filter((c) => c.cmd === "press").length).toBe(1);
});

test("a template picked in the tray takes the card on screen, and the next one still waits", async ({ page }) => {
  await installFakeBackend(page, { startupErrors: [broken, launchers] });
  await page.goto("/");
  const alert = page.getByRole("alert");
  await expect(alert).toContainText("`broken` did not load");

  await emitTemplateError(page, { name: "picked", message: "page grid width" });

  await expect(alert).toContainText("`picked` did not load");
  await alert.getByRole("button", { name: "Close" }).click();
  await expect(alert).toContainText("`launchers.json` did not load");
});
