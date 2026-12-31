import { readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";

import { expect, test } from "@playwright/test";

import { shot, startPlinth } from "./plinth.mjs";

const TEMPLATE = fileURLToPath(new URL("./panel", import.meta.url));

/** Two buttons in the same cell: it is read, and does not load. */
const BROKEN = `schema_version: "1.0"
metadata: { game: "Desktop", version: "real-panel", author: "plinth" }
pages:
  - id: main
    components:
      - { id: a, position: { row: 0, col: 0 }, keys: "m", label: "A" }
      - { id: b, position: { row: 0, col: 0 }, keys: "n", label: "B" }
sidebar: { default_side: right, components: [] }
`;
const REASON = "components a and b share a cell on page main";

test.describe.configure({ timeout: 120_000 });

/** Starts Plinth with `broken` as the last template, runs `check` on it, and closes it even if that fails. */
async function withABrokenTemplate(files, check, { prefs = {}, ...options } = {}) {
  const plinth = await startPlinth({
    ...options,
    template: TEMPLATE,
    prefs: { last_template: "broken.yaml", ...prefs },
    files: { "templates/broken.yaml": BROKEN, ...files },
  });
  try {
    await check(plinth);
  } finally {
    await plinth.stop();
  }
}

test("a last template that does not load is told at the start", async () => {
  await withABrokenTemplate({}, async ({ page, dir }) => {
    const alert = page.getByRole("alert");
    await expect(alert).toContainText("broken did not load");
    await expect(alert).toContainText(REASON);
    await shot(page, "startup-broken");

    await alert.getByRole("button", { name: "Close", exact: true }).click();
    await expect(alert).toHaveCount(0);

    // The panel under it works: it is the default template, and its lock locks.
    await page.getByRole("button", { name: "Lock", exact: true }).click();
    await expect(page.getByRole("button", { name: "Lock", exact: true })).toHaveAttribute("aria-pressed", "true");
    await expect(page.locator(".panel")).toHaveAttribute("data-locked", "true");

    // The choice is still saved, for when the file is mended.
    expect(JSON.parse(readFileSync(join(dir, "prefs.json"), "utf8")).last_template).toBe("broken.yaml");
  });
});

test("a launchers.json that is not valid is told after the template", async () => {
  await withABrokenTemplate({ "launchers.json": "{ not json" }, async ({ page }) => {
    const alert = page.getByRole("alert");
    await expect(alert).toContainText("broken did not load");
    await shot(page, "startup-broken-first");
    await alert.getByRole("button", { name: "Close", exact: true }).click();

    await expect(alert).toContainText("launchers.json did not load");
    await expect(alert).toContainText("No launcher is shown");
    await shot(page, "startup-launchers-second");
    await alert.getByRole("button", { name: "Close", exact: true }).click();
    await expect(alert).toHaveCount(0);
  });
});

test("in Spanish, a launchers.json that is not valid is told in Spanish, with the item of the menu that reads it again", async () => {
  const plinth = await startPlinth({
    template: TEMPLATE,
    files: { "launchers.json": "{ not json" },
    language: "es-ES",
  });
  try {
    const { page } = plinth;
    const menu = await plinth.traySubmenu();
    expect(menu).toContain("Recargar plantillas");

    const alert = page.getByRole("alert");
    const isTold = async () => {
      await expect(alert).toContainText("launchers.json no es válido: ");
      // Where it is wrong, as its reader says it.
      await expect(alert).toContainText("line 1 column");
      await expect(alert).toContainText("Recargar plantillas");
      await expect(alert).not.toContainText("No launcher is shown");
      await expect(alert).not.toContainText("Reload templates");
    };
    await test.step("at the start", async () => {
      await isTold();
      await shot(page, "startup-launchers-spanish");
      // By its place, whatever language its button is in.
      await alert.getByRole("button").click();
      await expect(alert).toHaveCount(0);
    });

    await test.step("and when that item is picked with the file still wrong", async () => {
      plinth.pickInTray("reload-templates");
      await isTold();
      await alert.getByRole("button").click();
      await expect(alert).toHaveCount(0);
    });

    await test.step("and nothing once it is mended", async () => {
      writeFileSync(join(plinth.dir, "launchers.json"), JSON.stringify({ launchers: [] }));
      plinth.pickInTray("reload-templates");
      // The menu answers after the pick, and what it had to tell is told by then.
      await plinth.traySubmenu();
      await page.waitForTimeout(500);
      await expect(alert).toHaveCount(0);
    });
  } finally {
    await plinth.stop();
  }
});

/** Nobody sees the panel: what failed waits, all of it, for Plinth settings, which do not open for it. */
test("off_what_failed_at_the_start_waits_in_the_settings", async () => {
  const wrong = { "launchers.json": "{ not json" };
  const off = { prefs: { panel_on_screen: false } };
  await withABrokenTemplate(
    wrong,
    async ({ page }) => {
      await page.waitForTimeout(2_000);
      const windows = page.context().pages().map((each) => each.url());
      expect(windows.filter((url) => url.endsWith("#settings")), "the settings opened").toEqual([]);
      await expect(page.getByRole("alert")).toHaveCount(0);
    },
    off,
  );
  await withABrokenTemplate(
    wrong,
    async (plinth) => {
      const { page, settingsPage: settings } = plinth;
      const told = settings.getByRole("alert");
      for (const said of ["broken did not load", REASON, "launchers.json did not load"]) await expect(told).toContainText(said);
      await shot(settings, "settings-startup-failures");

      // Another try in the tray is told there too, and to nobody else.
      plinth.pickInTray("reload-templates");
      await expect(told).not.toContainText("broken did not load");
      await expect(told).toContainText("launchers.json did not load");
      await expect(page.getByRole("alert")).toHaveCount(0);

      // Told once: the panel does not say any of it as it comes back.
      const isOn = settings.getByRole("checkbox", { name: "Show the panel on this PC", exact: true });
      await isOn.click();
      await expect(isOn).toBeChecked();
      await page.waitForTimeout(1_000);
      await expect(page.getByRole("alert")).toHaveCount(0);

      // With it on, it is the panel that tells, and the settings do not.
      plinth.pickInTray("reload-templates");
      await expect(page.getByRole("alert")).toContainText("launchers.json did not load");
      await expect(told).toHaveCount(0);
    },
    { ...off, settings: true },
  );
});
