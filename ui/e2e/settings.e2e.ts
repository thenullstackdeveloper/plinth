import { expect, test } from "@playwright/test";

import { calls, emitSettingsChanged, type FakeCall, installFakeBackend } from "./fakeBackend";

test.beforeEach(async ({ page }) => {
  await installFakeBackend(page);
});

/** The arguments of the last `set_display_settings` the UI sent. */
async function lastSet(page: Parameters<typeof calls>[0]): Promise<FakeCall["args"]> {
  const sets = (await calls(page)).filter((c) => c.cmd === "set_display_settings");
  return sets.at(-1)?.args;
}

test("the settings view lists the displays and saves a choice", async ({ page }) => {
  await page.goto("/#settings");
  const primaryWindow = page.getByRole("radio", { name: "Window on the primary display" });
  const display2 = page.getByRole("radio", { name: "DISPLAY2 · 2560×1440" });
  const fullScreen = page.getByRole("checkbox", { name: "Full screen" });
  await expect(primaryWindow).toBeChecked();
  await expect(page.getByRole("radio", { name: "DISPLAY1 · 1920×1080 (primary)" })).toBeVisible();
  await expect(display2).toBeVisible();
  // The panel is not drawn in the settings window.
  await expect(page.getByRole("button")).toHaveCount(0);

  await display2.check();
  await expect(fullScreen).toBeEnabled();
  await fullScreen.check();
  await expect.poll(() => lastSet(page)).toEqual({ monitor: "\\\\.\\DISPLAY2", fullScreen: true });

  await primaryWindow.check();
  await expect.poll(() => lastSet(page)).toEqual({ monitor: null, fullScreen: false });
  await expect(fullScreen).toBeDisabled();
  await expect(fullScreen).not.toBeChecked();
});

test("the settings view changes the key size", async ({ page }) => {
  await page.goto("/#settings");
  const small = page.getByRole("radio", { name: "Small", exact: true });
  const medium = page.getByRole("radio", { name: "Medium", exact: true });
  await expect(page.getByRole("group", { name: "Key size" })).toBeVisible();
  await expect(medium).toBeChecked();
  await expect(small).not.toBeChecked();

  await small.click();
  await expect
    .poll(async () => (await calls(page)).filter((c) => c.cmd === "set_key_size").at(-1)?.args)
    .toEqual({ keySize: "small" });
  await expect(small).toBeChecked();
  await expect(medium).not.toBeChecked();
  await expect(page.getByRole("alert")).toHaveCount(0);
});

test("the settings view says the grid that fits with each key size", async ({ page }) => {
  await page.goto("/#settings");
  const keySize = page.getByRole("group", { name: "Key size" });
  await expect(page.getByRole("radio", { name: "Medium", exact: true })).toBeChecked();
  await expect(keySize.getByText("Your panel fits up to 3 rows × 8 keys")).toBeVisible();

  await page.getByRole("radio", { name: "Large", exact: true }).click();
  await expect(keySize.getByText("Your panel fits up to 2 rows × 7 keys")).toBeVisible();
  await expect(page.getByText("Your panel fits up to 3 rows × 8 keys")).toHaveCount(0);

  await page.getByRole("radio", { name: "Small", exact: true }).click();
  await expect(keySize.getByText("Your panel fits up to 3 rows × 10 keys")).toBeVisible();
  await expect(page.getByText("Your panel fits up to 2 rows × 7 keys")).toHaveCount(0);
});

test("the settings view changes the layout", async ({ page }) => {
  await page.goto("/#settings");
  const fill = page.getByRole("radio", { name: "Fill screen" });
  const fixed = page.getByRole("radio", { name: "Fixed keys" });
  await expect(page.getByRole("group", { name: "Layout" })).toBeVisible();
  await expect(fill).toBeChecked();
  await expect(fixed).not.toBeChecked();

  await fixed.click();
  await expect
    .poll(async () => (await calls(page)).filter((c) => c.cmd === "set_layout").at(-1)?.args)
    .toEqual({ layout: "fixed" });
  await expect(fixed).toBeChecked();
  await expect(fill).not.toBeChecked();
  await expect(page.getByText("The size of every key")).toBeVisible();
  await expect(page.getByRole("alert")).toHaveCount(0);
});

test("settings saves the animations choice", async ({ page }) => {
  await page.goto("/#settings");
  const always = page.getByRole("radio", { name: "Always animate" });
  const reduce = page.getByRole("radio", { name: "Reduce motion" });
  await expect(page.getByRole("group", { name: "Animations" })).toBeVisible();
  await expect(always).toBeChecked();
  await expect(reduce).not.toBeChecked();
  await expect(page.getByText("Slides and zooms even when Windows asks for less motion")).toBeVisible();

  await reduce.click();
  await expect
    .poll(async () => (await calls(page)).filter((c) => c.cmd === "set_motion").at(-1)?.args)
    .toEqual({ motion: "reduced" });
  await expect(reduce).toBeChecked();
  await expect(always).not.toBeChecked();
  await expect(page.getByText("Fades instead of sliding or zooming")).toBeVisible();
  await expect(page.getByText("Slides and zooms even when Windows asks for less motion")).toHaveCount(0);
  await expect(page.getByRole("alert")).toHaveCount(0);
});

test("settings keeps the mouse off the panel until it is unchecked", async ({ page }) => {
  await page.goto("/#settings");
  const box = page.getByRole("checkbox", { name: "Keep the mouse off the panel" });
  await expect(box).toBeChecked();
  await expect(page.getByText("Only while the panel is full screen, on a display that is not the main one")).toBeVisible();

  await box.uncheck();
  await expect
    .poll(async () => (await calls(page)).filter((c) => c.cmd === "set_keep_mouse_off").at(-1)?.args)
    .toEqual({ on: false });
  await expect(box).not.toBeChecked();
});

test("settings puts the sidebar on the side chosen", async ({ page }) => {
  await page.goto("/#settings");
  const left = page.getByRole("radio", { name: "Left", exact: true });
  const right = page.getByRole("radio", { name: "Right", exact: true });
  await expect(page.getByRole("group", { name: "Sidebar side" })).toBeVisible();
  await expect(right).toBeChecked();

  await left.click();
  await expect
    .poll(async () => (await calls(page)).filter((c) => c.cmd === "set_sidebar_side").at(-1)?.args)
    .toEqual({ side: "left" });
  await expect(left).toBeChecked();
  await expect(right).not.toBeChecked();
});

test("settings follows the mouse button of the panel without a reload", async ({ page }) => {
  await page.goto("/#settings");
  const box = page.getByRole("checkbox", { name: "Keep the mouse off the panel" });
  await expect(box).toBeChecked();
  // The view listens before the panel says anything.
  await expect
    .poll(async () => (await calls(page)).filter((c) => c.cmd === "plugin:event|listen").length)
    .toBeGreaterThanOrEqual(2);
  const loads = await page.evaluate(() => performance.getEntriesByType("navigation").length);

  await emitSettingsChanged(page, { keepMouseOff: false });

  await expect(box).not.toBeChecked();
  expect(await page.evaluate(() => performance.getEntriesByType("navigation").length)).toBe(loads);
});
