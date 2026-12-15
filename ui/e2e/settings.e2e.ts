import { expect, test } from "@playwright/test";

import { calls, type FakeCall, installFakeBackend } from "./fakeBackend";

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
