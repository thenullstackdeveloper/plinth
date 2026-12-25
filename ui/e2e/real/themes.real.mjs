import { readdirSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { setTimeout as pause } from "node:timers/promises";
import { fileURLToPath } from "node:url";

import { expect, test } from "@playwright/test";

import { shot, startPlinth } from "./plinth.mjs";

const REFERENCE = fileURLToPath(new URL("../../../crates/plinth-tauri/tests/reference", import.meta.url));

/** The reference templates of the themes: each folder `theme-…`. */
const THEMES = readdirSync(REFERENCE, { withFileTypes: true })
  .filter((entry) => entry.isDirectory() && entry.name.startsWith("theme-"))
  .map((entry) => entry.name)
  .sort();

/** How long to wait before saying that no error came: one comes after the panel is drawn. */
const QUIET_MS = 700;

test.describe.configure({ timeout: 120_000 });

/** The `theme:` of the template in `folder`. */
function themeOf(folder) {
  const theme = /^theme: *([a-z][a-z0-9-]*)/m.exec(readFileSync(join(folder, "template.yaml"), "utf8"))?.[1];
  if (!theme) throw new Error(`${folder} names no theme.`);
  return theme;
}

/**
 * How many buttons the panel has, pages and sidebar, and the names of those not whole inside it. The panel
 * is no larger than the window, and half a pixel is only rounding.
 */
function buttonsOf(page) {
  return page.evaluate(() => {
    const panel = document.querySelector(".panel").getBoundingClientRect();
    const buttons = [...document.querySelectorAll(".panel .plinth-button")];
    const outside = buttons.filter((button) => {
      const { left, top, right, bottom, width, height } = button.getBoundingClientRect();
      const inside =
        left >= Math.max(panel.left, 0) - 0.5 &&
        top >= Math.max(panel.top, 0) - 0.5 &&
        right <= Math.min(panel.right, innerWidth) + 0.5 &&
        bottom <= Math.min(panel.bottom, innerHeight) + 0.5;
      return !inside || width < 1 || height < 1;
    });
    return {
      onPage: document.querySelectorAll(".page .plinth-button").length,
      outside: outside.map((button) => button.textContent),
    };
  });
}

test("the reference templates of the themes are found", () => {
  expect(THEMES.length).toBeGreaterThanOrEqual(6);
});

for (const name of THEMES) {
  test(`${name} starts and is drawn without errors`, async () => {
    const template = join(REFERENCE, name);
    const plinth = await startPlinth({ template });
    try {
      const { page } = plinth;
      await pause(QUIET_MS);
      // Before any check, so that a failure can be seen too.
      await shot(page, name);

      // A template that does not load gives way to another one, with another theme.
      await expect(page.locator(".panel")).toHaveAttribute("data-plinth-theme", themeOf(template));
      // Neither the card of a template nor the strip of a press.
      await expect(page.getByRole("alert")).toHaveCount(0);
      const { onPage, outside } = await buttonsOf(page);
      expect(onPage).toBeGreaterThan(0);
      expect(outside, "buttons not whole inside the panel").toEqual([]);
    } finally {
      await plinth.stop();
    }
    // Once it has closed, so what it says as it closes counts too.
    expect(plinth.stderr().split(/\r?\n/).filter((line) => line.startsWith("plinth:"))).toEqual([]);
  });
}
