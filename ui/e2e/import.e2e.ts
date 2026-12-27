import { expect, test } from "@playwright/test";

import { calls, DEFAULT_IMPORT_DONE, DEFAULT_IMPORT_SUMMARY, installFakeBackend } from "./fakeBackend";

/** The commands of the import the UI sent, in order, with their arguments. */
async function importCalls(page: Parameters<typeof calls>[0]) {
  return (await calls(page)).filter((c) => c.cmd.startsWith("import_"));
}

test("the import window lists what was left out and changed, with why", async ({ page }) => {
  await installFakeBackend(page);
  await page.goto("/#import");
  await expect(page.getByRole("heading", { name: "Import Stream Deck profile" })).toBeVisible();
  await expect(page.getByText(/with 2 pages and 16 buttons/)).toBeVisible();
  await expect(
    page.getByText("Shortcuts are imported as the profile sends them: an app in another language may use other keys."),
  ).toBeVisible();
  const lost = page.getByRole("region", { name: "Left out" });
  await expect(lost.getByRole("listitem")).toHaveCount(1);
  await expect(lost.getByRole("listitem")).toContainText("Sky");
  await expect(lost.getByRole("listitem")).toContainText("page_2, row 0, column 1");
  await expect(lost.getByRole("listitem")).toContainText(DEFAULT_IMPORT_SUMMARY.notes[0].reason);
  const changed = page.getByRole("region", { name: "Changed" });
  await expect(changed.getByRole("listitem")).toContainText(DEFAULT_IMPORT_SUMMARY.notes[1].reason);
  // The panel is not drawn in the import window.
  await expect(page.getByRole("button")).toHaveCount(2);
});

test("Import asks for the folder and shows where the template went", async ({ page }) => {
  await installFakeBackend(page);
  await page.goto("/#import");
  await page.getByRole("button", { name: "Import" }).click();
  await expect(page.getByRole("status")).toContainText(DEFAULT_IMPORT_DONE.path!);
  await expect(page.getByRole("status")).toContainText("It is in My templates");
  await expect.poll(() => importCalls(page)).toEqual([
    { cmd: "import_summary", args: {} },
    { cmd: "import_accept", args: { launchers: [] } },
  ]);
  await expect(page.getByRole("button", { name: "Import" })).toHaveCount(0);
  await page.getByRole("button", { name: "Close" }).click();
  await expect.poll(async () => (await importCalls(page)).at(-1)?.cmd).toBe("import_cancel");
});

test("each launcher shows what it opens, unticked, and Import sends only the ticked ones", async ({ page }) => {
  await installFakeBackend(page);
  await page.goto("/#import");
  const launchers = page.getByRole("region", { name: "Launchers" });
  await expect(launchers.getByRole("listitem")).toHaveCount(DEFAULT_IMPORT_SUMMARY.launchers.length);
  for (const [index, launcher] of DEFAULT_IMPORT_SUMMARY.launchers.entries()) {
    const item = launchers.getByRole("listitem").nth(index);
    await expect(item).toContainText(launcher.name);
    await expect(item).toContainText(launcher.target);
    await expect(item).toContainText("Opens something outside Plinth");
    await expect(item.getByRole("checkbox", { name: launcher.name })).not.toBeChecked();
  }
  await launchers.getByRole("checkbox", { name: "notepad" }).check();
  await page.getByRole("button", { name: "Import" }).click();
  await expect(page.getByRole("status")).toContainText(DEFAULT_IMPORT_DONE.path!);
  await expect.poll(() => importCalls(page)).toEqual([
    { cmd: "import_summary", args: {} },
    { cmd: "import_accept", args: { launchers: ["notepad"] } },
  ]);
});

test("each launcher's box and name are in one line a finger can hit", async ({ page }) => {
  await installFakeBackend(page);
  await page.goto("/#import");
  const label = page.locator("label", { has: page.getByRole("checkbox", { name: "notepad" }) });
  const measured = await label.evaluate((line) => {
    const box = line.querySelector("input")!.getBoundingClientRect();
    const text = document.createRange();
    text.selectNodeContents([...line.childNodes].find((node) => node.textContent?.trim())!);
    const name = text.getBoundingClientRect();
    const middle = (r: DOMRect) => r.top + r.height / 2;
    return {
      height: line.getBoundingClientRect().height,
      gap: name.left - box.right,
      apart: Math.abs(middle(box) - middle(name)),
    };
  });
  expect(measured.height).toBeGreaterThanOrEqual(44);
  expect(measured.apart).toBeLessThan(2);
  // The margin a browser gives a checkbox is less.
  expect(measured.gap).toBeGreaterThanOrEqual(8);
});

test("Cancel lets the import go", async ({ page }) => {
  await installFakeBackend(page);
  await page.goto("/#import");
  await page.getByRole("button", { name: "Cancel" }).click();
  await expect.poll(() => importCalls(page)).toEqual([
    { cmd: "import_summary", args: {} },
    { cmd: "import_cancel", args: {} },
  ]);
});

test("a profile that cannot be imported shows why, with no Import", async ({ page }) => {
  const error = "`notes.streamDeckProfile` is not a Stream Deck profile";
  await installFakeBackend(page, {
    importSummary: { ...DEFAULT_IMPORT_SUMMARY, notes: [], pages: 0, buttons: 0, error },
  });
  await page.goto("/#import");
  await expect(page.getByRole("alert")).toHaveText(error);
  await expect(page.getByRole("button", { name: "Import" })).toHaveCount(0);
  await expect(page.getByRole("region")).toHaveCount(0);
  await page.getByRole("button", { name: "Close" }).click();
  await expect.poll(async () => (await importCalls(page)).at(-1)?.cmd).toBe("import_cancel");
});

test("a profile with nothing to import lists what was left out and saves its report", async ({ page }) => {
  const saved = "D:\\Decks\\Live Plugins.import-report.json";
  await installFakeBackend(page, {
    importSummary: {
      ...DEFAULT_IMPORT_SUMMARY,
      profile: "Live: Plugins!",
      folderName: "Live Plugins",
      pages: 0,
      buttons: 0,
      notes: [DEFAULT_IMPORT_SUMMARY.notes[0]],
      launchers: [],
      reportOnly: true,
    },
    importDone: { path: saved, inMyTemplates: false, launchersError: null },
  });
  await page.goto("/#import");
  await expect(page.getByText(/has nothing Plinth can import/)).toBeVisible();
  const lost = page.getByRole("region", { name: "Left out" });
  await expect(lost.getByRole("listitem")).toHaveCount(1);
  await expect(lost.getByRole("listitem")).toContainText(DEFAULT_IMPORT_SUMMARY.notes[0].reason);
  await expect(page.getByRole("button", { name: "Import" })).toHaveCount(0);
  await page.getByRole("button", { name: "Save report…" }).click();
  await expect(page.getByRole("status")).toHaveText(`Saved to ${saved}.`);
  await expect.poll(() => importCalls(page)).toEqual([
    { cmd: "import_summary", args: {} },
    { cmd: "import_save_report", args: {} },
  ]);
  await expect(page.getByRole("button", { name: "Save report…" })).toHaveCount(0);
  await page.getByRole("button", { name: "Close" }).click();
  await expect.poll(async () => (await importCalls(page)).at(-1)?.cmd).toBe("import_cancel");
});
