import { expect, type Page, test } from "@playwright/test";

import { drawing, look, metered, nameField, openMetered, param, savedDraft, small, tabs, widgetPanel } from "./editorWidgets";
import { emitPluginStopped } from "./fakeBackend";

// The page of the settings window as it opens, as in settings.e2e.ts.
test.use({ viewport: { width: 1040, height: 660 } });

const OFF = /\boff\b/;
const section = (page: Page, name: string) => page.locator(".settings-window__menu").getByRole("button", { name, exact: true });
/** Goes to Plugins, turns Performance Meter on or off there, and comes back. */
async function turn(page: Page): Promise<void> {
  await section(page, "Plugins").click();
  await page.locator(".plugins").getByRole("checkbox").click();
  await section(page, "Buttons").click();
  await expect(page.locator(".editor-card")).toBeVisible();
}

for (const isDirty of [false, true]) {
  const how = isDirty ? "with changes that are not saved" : "with nothing to save";
  test(`the card of a widget says it is off once it is turned off in Plugins, and no longer once it is on, ${how}`, async ({ page }) => {
    await openMetered(page);
    await small(page, "radar").click();
    if (isDirty) await nameField(page).fill("Load");
    await expect(widgetPanel(page)).not.toContainText(OFF);
    await turn(page);
    await expect(widgetPanel(page)).toContainText(OFF);
    await turn(page);
    await expect(widgetPanel(page)).not.toContainText(OFF);
    await expect(nameField(page), "the draft stays").toHaveValue(isDirty ? "Load" : "CPU");
  });

  test(`it says it is off as it stops by itself, and is still changed, ${how}`, async ({ page }) => {
    await openMetered(page);
    await small(page, "radar").click();
    if (isDirty) await nameField(page).fill("Load");
    await expect(widgetPanel(page)).not.toContainText(OFF);
    await emitPluginStopped(page, "outOfTime");
    await expect(widgetPanel(page)).toContainText(OFF);
    await param(page, "measure").selectOption("memory");
    await look(page, "bar").click();
    await expect.poll(async () => (await drawing(page, "radar"))?.value).toBe("61%");
    expect((await savedDraft(page)).buttons.find(({ id }) => id === "radar")?.widget).toMatchObject({ look: "bar", params: { measure: "memory" } });
  });

  test(`a limit of the user is seen in the small panel, ${how}`, async ({ page }) => {
    await openMetered(page, { ...metered(), plugins: { mine: { cpu_warn: 40 } } });
    await small(page, "bar").click();
    if (isDirty) await nameField(page).fill("Load");
    await expect.poll(async () => (await drawing(page, "bar"))?.level).toBe("warn");
    // The memory has its own.
    expect((await drawing(page, "gauge"))?.level).toBe("ok");
    const warned = await small(page, "bar").evaluate((key) => getComputedStyle(key).backgroundColor);
    await section(page, "Plugins").click();
    await page.locator(".plugins").getByRole("button", { name: /^Back to/ }).first().click();
    await section(page, "Buttons").click();
    await expect.poll(async () => (await drawing(page, "bar"))?.level).toBe("ok");
    expect(await small(page, "bar").evaluate((key) => getComputedStyle(key).backgroundColor)).not.toBe(warned);
  });
}

test("the disc of an icon is no colour of a widget, and is one of any other button", async ({ page }) => {
  await openMetered(page);
  const colours = page.getByRole("group", { name: "Colours", exact: true }).locator(".colour-list__name");
  for (const [id, has] of [["map", true], ["radar", false], ["gauge", false], ["cpu", true]] as const) {
    await small(page, id).click();
    await tabs(page).last().click();
    await expect(colours).toHaveCount(has ? 8 : 7);
    expect((await colours.allTextContents()).includes("Disc"), id).toBe(has);
    // That of the icon is of the drawing.
    await expect(colours.filter({ hasText: /^Icon$/ })).toHaveCount(1);
  }
});
