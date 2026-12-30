import { expect, test } from "@playwright/test";

import {
  calls,
  DEFAULT_IMPORT_DONE,
  DEFAULT_IMPORT_SUMMARY,
  emitLanguageChanged,
  installFakeBackend,
  TEN_LANGUAGES,
} from "./fakeBackend";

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

test("the summary says the title the template will have, and not its folder", async ({ page }) => {
  await installFakeBackend(page, {
    importSummary: { ...DEFAULT_IMPORT_SUMMARY, profile: "Mist: raid!", folderName: "Mist raid", title: "Mist: raid! 2" },
  });
  await page.goto("/#import");
  const summary = page.locator(".import-view__summary", { hasText: "with 2 pages" });
  await expect(summary.locator("strong")).toHaveText(["Mist: raid!", "Mist: raid! 2"]);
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
  await expect(page.getByRole("alert")).toHaveText("notes.streamDeckProfile is not a Stream Deck profile");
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

const IN_SPANISH = { offered: TEN_LANGUAGES, chosen: "es" };

/** `DEFAULT_IMPORT_SUMMARY` as Rust answers it in Spanish. */
const SUMMARY_IN_SPANISH = {
  ...DEFAULT_IMPORT_SUMMARY,
  notes: [
    {
      ...DEFAULT_IMPORT_SUMMARY.notes[0],
      reason: "Es una acción del plugin Weather (com.example.weather.now): Plinth no ejecuta plugins.",
    },
    {
      ...DEFAULT_IMPORT_SUMMARY.notes[1],
      reason: "Su Cmd ahora es Ctrl (era cmd+c): un atajo de una aplicación de macOS puede hacer otra cosa aquí.",
    },
  ],
};

test("in Spanish the whole import is in it, from the profile to the template", async ({ page }) => {
  await installFakeBackend(page, { language: IN_SPANISH, importSummary: SUMMARY_IN_SPANISH });
  await page.goto("/?lang=es#import");
  const main = page.getByRole("main");
  await expect(page.getByRole("heading", { level: 1 })).toHaveText("Importar perfil de Stream Deck");
  await expect(main).toContainText("MESH se convierte en la plantilla MESH, con 2 páginas y 16 botones.");
  const lost = page.getByRole("region", { name: "Se queda fuera", exact: true });
  await expect(lost.getByRole("listitem")).toHaveText([
    `Skypage_2, fila 0, columna 1${SUMMARY_IN_SPANISH.notes[0].reason}`,
  ]);
  const changed = page.getByRole("region", { name: "Ha cambiado", exact: true });
  await expect(changed.getByRole("listitem")).toContainText(SUMMARY_IN_SPANISH.notes[1].reason);
  // Nothing of the window is left in English.
  await expect(main).not.toContainText(/\b(the|template|buttons?|pages|row|column|Import|Cancel|Launchers|Opens)\b/);

  await page.getByRole("checkbox", { name: "notepad" }).check();
  await page.getByRole("button", { name: "Importar", exact: true }).click();
  await expect(page.getByRole("status")).toHaveText(
    `Importada en ${DEFAULT_IMPORT_DONE.path!}. Está en Mis plantillas, en el menú de la bandeja.`,
  );
  await page.getByRole("button", { name: "Cerrar", exact: true }).click();
  await expect.poll(() => importCalls(page)).toEqual([
    { cmd: "import_summary", args: {} },
    { cmd: "import_accept", args: { launchers: ["notepad"] } },
    { cmd: "import_cancel", args: {} },
  ]);
});

for (const [lang, pages, buttons, said] of [
  ["en", 1, 1, "MESH becomes the template MESH, with 1 page and 1 button."],
  ["en", 1, 2, "MESH becomes the template MESH, with 1 page and 2 buttons."],
  ["en", 2, 1, "MESH becomes the template MESH, with 2 pages and 1 button."],
  ["es", 1, 1, "MESH se convierte en la plantilla MESH, con 1 página y 1 botón."],
  ["es", 1, 2, "MESH se convierte en la plantilla MESH, con 1 página y 2 botones."],
  ["es", 2, 1, "MESH se convierte en la plantilla MESH, con 2 páginas y 1 botón."],
] as const) {
  test(`in ${lang} the import counts ${pages} and ${buttons} each in its form`, async ({ page }) => {
    await installFakeBackend(page, {
      language: { offered: TEN_LANGUAGES, chosen: lang },
      importSummary: { ...DEFAULT_IMPORT_SUMMARY, pages, buttons, notes: [], launchers: [] },
    });
    await page.goto(`/?lang=${lang}#import`);
    await expect(page.getByRole("main").getByText(said, { exact: true })).toBeVisible();
    await expect(
      page.getByText(
        lang === "en" ? "Everything in the profile is imported." : "Todo lo que hay en el perfil se importa.",
        { exact: true },
      ),
    ).toBeVisible();
  });
}

test("another language changes the import that is open, with its notes, and keeps what was ticked", async ({ page }) => {
  await installFakeBackend(page, { language: { offered: TEN_LANGUAGES } });
  await page.goto("/#import");
  const notes = page.getByRole("listitem");
  await expect(notes.filter({ hasText: DEFAULT_IMPORT_SUMMARY.notes[0].reason })).toHaveCount(1);
  await page.getByRole("checkbox", { name: "notepad" }).check();
  // From now on Rust answers in Spanish.
  await page.evaluate((summary) => {
    const internals = (window as unknown as { __TAURI_INTERNALS__: { invoke: (...args: unknown[]) => unknown } })
      .__TAURI_INTERNALS__;
    const invoke = internals.invoke;
    internals.invoke = (cmd, ...rest) => (cmd === "import_summary" ? Promise.resolve(summary) : invoke(cmd, ...rest));
  }, SUMMARY_IN_SPANISH);
  await emitLanguageChanged(page, "es");
  await expect(page.getByRole("heading", { level: 1 })).toHaveText("Importar perfil de Stream Deck");
  await expect(notes.filter({ hasText: SUMMARY_IN_SPANISH.notes[0].reason })).toHaveCount(1);
  await expect(notes.filter({ hasText: DEFAULT_IMPORT_SUMMARY.notes[0].reason })).toHaveCount(0);
  await expect(page.getByRole("checkbox", { name: "notepad" })).toBeChecked();
});

test("the import window scrolls with a dark bar, and names what it says as code", async ({ page }) => {
  const [note] = DEFAULT_IMPORT_SUMMARY.notes;
  const notes = Array.from({ length: 30 }, () => ({ ...note, reason: "it opens `raid`" }));
  await installFakeBackend(page, { importSummary: { ...DEFAULT_IMPORT_SUMMARY, notes } });
  await page.goto("/#import");
  await expect(page.getByText("it opens raid").first()).toBeVisible();
  await expect(page.getByText("it opens raid").first().locator("code")).toHaveText("raid");
  const view = page.locator("main.settings");
  expect(await view.evaluate((element) => element.scrollHeight > element.clientHeight)).toBe(true);
  await expect(view).toHaveCSS("color-scheme", "dark");
});
