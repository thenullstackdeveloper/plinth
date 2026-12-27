import { readdirSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { setTimeout as pause } from "node:timers/promises";
import { fileURLToPath } from "node:url";

import { expect, test } from "@playwright/test";

import { shot, startPlinth } from "./plinth.mjs";

const REFERENCE = fileURLToPath(new URL("../../../crates/plinth-tauri/tests/reference", import.meta.url));

/** The reference template for a game, whose name says no theme. */
const NIEBLA = "niebla";

/** The reference templates with a theme: each folder `theme-…`, and `niebla`. */
const THEMES = readdirSync(REFERENCE, { withFileTypes: true })
  .filter((entry) => entry.isDirectory() && (entry.name.startsWith("theme-") || entry.name === NIEBLA))
  .map((entry) => entry.name)
  .sort();

/** The labels `niebla` shows on its keys, but the clock's. */
const NIEBLA_LABELS = ["Return to base", "Map", "Journal", "Crafting", "Backpack", "Character", "Skills", "Quit"];

/** How long to wait before saying that no error came: one comes after the panel is drawn. */
const QUIET_MS = 700;

test.describe.configure({ timeout: 120_000 });

/** The `theme:` of the template in `folder`: its name, or the `base:` of the one it changes. */
function themeOf(folder) {
  const yaml = readFileSync(join(folder, "template.yaml"), "utf8");
  const theme = (/^theme: *([a-z][a-z0-9-]*)/m.exec(yaml) ??
    // Its lines are the indented ones under `theme:`.
    /^theme: *(?:#.*)?\r?\n(?:[ \t]+.*\r?\n)*?[ \t]+base: *["']?([a-z][a-z0-9-]*)/m.exec(yaml))?.[1];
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

/**
 * The labels seen on the keys, pages and sidebar, each with whether it takes only one line: less than
 * one and a half of its `line-height`, as two lines measure a hair under twice, each rounded down.
 */
function labelsOf(page) {
  return page.evaluate(() =>
    [...document.querySelectorAll(".panel .plinth-button__label")].map((label) => ({
      text: label.textContent,
      oneLine: label.getBoundingClientRect().height < 1.5 * Number.parseFloat(getComputedStyle(label).lineHeight),
    })),
  );
}

test("the reference templates of the themes are found", () => {
  expect(THEMES.filter((name) => name !== NIEBLA).length).toBeGreaterThanOrEqual(6);
  expect(THEMES).toContain(NIEBLA);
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
      if (name === NIEBLA) {
        const labels = await labelsOf(page);
        // Every key but Lock and Switch side, which show only their icon; the clock's says the time.
        expect(labels.map(({ text }) => text)).toEqual(expect.arrayContaining(NIEBLA_LABELS));
        expect(labels).toHaveLength(NIEBLA_LABELS.length + 1);
        expect(labels.filter(({ oneLine }) => !oneLine), "labels on more than one line").toEqual([]);
      }
    } finally {
      await plinth.stop();
    }
    // Once it has closed, so what it says as it closes counts too.
    expect(plinth.stderr().split(/\r?\n/).filter((line) => line.startsWith("plinth:"))).toEqual([]);
  });
}
