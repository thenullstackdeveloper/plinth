import { readFileSync } from "node:fs";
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
const REASON = "components `a` and `b` share a cell on page main";

test.describe.configure({ timeout: 120_000 });

/** Starts Plinth with `broken` as the last template, runs `check` on it, and closes it even if that fails. */
async function withABrokenTemplate(files, check) {
  const plinth = await startPlinth({
    template: TEMPLATE,
    prefs: { last_template: "broken.yaml" },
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
    await expect(alert).toContainText("`broken` did not load");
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
    await expect(alert).toContainText("`broken` did not load");
    await shot(page, "startup-broken-first");
    await alert.getByRole("button", { name: "Close", exact: true }).click();

    await expect(alert).toContainText("`launchers.json` did not load");
    await expect(alert).toContainText("No launcher is shown");
    await shot(page, "startup-launchers-second");
    await alert.getByRole("button", { name: "Close", exact: true }).click();
    await expect(alert).toHaveCount(0);
  });
});
