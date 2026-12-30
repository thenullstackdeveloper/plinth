import { expect, type Page, test } from "@playwright/test";

import { calls, emitTemplateError, installFakeBackend, TEN_LANGUAGES } from "./fakeBackend";
import defaultTheme from "../src/testing/fixtures/themes/default.json" with { type: "json" };

const message = "components `a` and `b` share a cell on page 0";
const broken = { name: "broken", message, original: null };
const launchers = {
  name: "launchers.json",
  message: "launchers.json is not valid: expected value at line 1 column 1",
  original: null,
};

test("an invalid template's reason shows on the panel and Close dismisses it", async ({ page }) => {
  await installFakeBackend(page);
  await page.goto("/");
  await expect(page.getByRole("button", { name: "Volume up" })).toBeVisible();

  await emitTemplateError(page, broken);

  const alert = page.getByRole("alert");
  await expect(alert).toContainText("broken did not load");
  await expect(alert).toContainText("components a and b share a cell on page 0");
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
  await expect(page.getByRole("alert")).toContainText("broken did not load");

  expect(await reloads()).toBe(before);
});

test("what did not load at the start is told one card after another, and then the panel works", async ({ page }) => {
  await installFakeBackend(page, { startupErrors: [broken, launchers] });
  await page.goto("/");

  // One card at a time: a second `alert` would fail these.
  const alert = page.getByRole("alert");
  await expect(alert).toContainText("broken did not load");
  await expect(alert).toContainText("components a and b share a cell on page 0");
  await alert.getByRole("button", { name: "Close" }).click();
  await expect(alert).toContainText("launchers.json did not load");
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
  await expect(alert).toContainText("broken did not load");

  await emitTemplateError(page, { name: "picked", message: "page grid width", original: null });

  await expect(alert).toContainText("picked did not load");
  await alert.getByRole("button", { name: "Close" }).click();
  await expect(alert).toContainText("launchers.json did not load");
});

/** The panel of a Plinth in Spanish. */
async function openInSpanish(page: Page): Promise<void> {
  await installFakeBackend(page, { language: { offered: TEN_LANGUAGES, chosen: "es" } });
  await page.goto("/?lang=es");
  await expect(page.getByRole("button", { name: "Volume up" })).toBeVisible();
}

const UNCLOSED = {
  name: "raid",
  message: "el archivo no es YAML válido: hay un error en la línea 6, columna 1",
  original: "invalid YAML: did not find expected ',' or '}' at line 6 column 1, while parsing a flow mapping",
};

test("in Spanish the card has the reason, and under it, smaller, the original in English", async ({ page }) => {
  await openInSpanish(page);
  const focused = () => page.evaluate(() => document.activeElement?.tagName);
  const before = await focused();
  await emitTemplateError(page, UNCLOSED);

  const card = page.getByRole("alert");
  await expect(card).toContainText("raid no se cargó");
  const reason = card.getByText(UNCLOSED.message, { exact: true });
  const original = card.locator('[lang="en"]');
  await expect(reason).toBeInViewport({ ratio: 1 });
  await expect(original).toHaveText(UNCLOSED.original);
  await expect(original).toBeInViewport({ ratio: 1 });

  const [over, under] = [(await reason.boundingBox())!, (await original.boundingBox())!];
  expect(under.y).toBeGreaterThanOrEqual(over.y + over.height);
  const size = (text: typeof reason) => text.evaluate((element) => parseFloat(getComputedStyle(element).fontSize));
  expect(await size(original)).toBeLessThan(await size(reason));
  // The card takes no focus.
  expect(await focused()).toBe(before);
});

test("in English the card says the reason once", async ({ page }) => {
  await installFakeBackend(page);
  await page.goto("/");
  await expect(page.getByRole("button", { name: "Volume up" })).toBeVisible();
  await emitTemplateError(page, { name: "raid", message: UNCLOSED.original, original: null });

  const card = page.getByRole("alert");
  await expect(card).toHaveText(`raid did not load${UNCLOSED.original}Close`);
  await expect(card.locator("[lang]")).toHaveCount(0);
});

/** The longest reason there is in Spanish: a tone that is not one. */
const NO_TONE =
  '"red" no es válido en `/pages/0/components/0/tone`; las opciones son "accent", "danger", "warning", "success", "info", ' +
  '"muted", "group-1", "group-2", "group-3", "group-4", "group-5", "group-6"';

for (const [kind, original] of [
  ["words", "unknown key name in it ".repeat(18).slice(0, 400)],
  ["one word", "x".repeat(400)],
]) {
  test(`an original of 400 letters, in ${kind}, does not cover Close, and is read to its end`, async ({ page }) => {
    // The panel of a small display.
    await page.setViewportSize({ width: 600, height: 220 });
    await openInSpanish(page);
    expect(original).toHaveLength(400);
    await emitTemplateError(page, { name: "raid", message: NO_TONE, original });

    const card = page.getByRole("alert");
    const close = card.getByRole("button", { name: "Cerrar" });
    await expect(card.locator('[lang="en"]')).toHaveText(original.trim());
    await expect(close).toBeInViewport({ ratio: 1 });
    /** Whether the four corners of Close, a little inside, and its middle are its own. */
    const isClear = () =>
      close.evaluate((button) => {
        const { left, right, top, bottom } = button.getBoundingClientRect();
        const points = [
          [left + 6, top + 6],
          [right - 6, top + 6],
          [left + 6, bottom - 6],
          [right - 6, bottom - 6],
          [(left + right) / 2, (top + bottom) / 2],
        ];
        return points.every(([x, y]) => button.contains(document.elementFromPoint(x, y)));
      });
    expect(await isClear()).toBe(true);

    // Its last letter is reached with the wheel, and Close is still there.
    // The pointer goes just over Close by hand: `hover` would scroll by itself.
    const [around, button] = [(await card.boundingBox())!, (await close.boundingBox())!];
    await page.mouse.move(around.x + around.width / 2, button.y - 16);
    await page.mouse.wheel(0, 2_000);
    const lastIsSeen = () =>
      card.locator('[lang="en"]').evaluate((element) => {
        const range = document.createRange();
        range.selectNodeContents(element);
        const letters = range.getBoundingClientRect();
        return element.contains(document.elementFromPoint(letters.left + 4, letters.bottom - 4));
      });
    await expect.poll(lastIsSeen).toBe(true);
    expect(await isClear()).toBe(true);

    await close.click();
    await expect(card).toHaveCount(0);
  });
}

/** The part of the card that scrolls: how tall and wide what it holds is, and how much of it is seen. */
const scrolled = (page: Page) =>
  page.locator(".template-error-card__reason").evaluate((element) => ({
    height: element.scrollHeight,
    seen: element.clientHeight,
    width: element.scrollWidth,
    across: element.clientWidth,
  }));

/** The scales Windows offers, and the shortest and the usual lines: letters taller than their line overflow it. */
for (const scale of [1, 1.25, 1.5, 1.75, 2, 2.5]) {
  test.describe(`at a scale of ${scale * 100} %`, () => {
    test.use({ deviceScaleFactor: scale });

    for (const lineHeight of ["1", "1.2"]) {
      test(`a reason of one line has nothing to scroll, on lines of ${lineHeight}`, async ({ page }) => {
        await installFakeBackend(page, { theme: { ...defaultTheme.vars, "--plinth-font-label-line-height": lineHeight } });
        await page.goto("/");
        await expect(page.getByRole("button", { name: "Volume up" })).toBeVisible();
        for (const error of [broken, { ...broken, original: "`a` and `b` share a cell" }]) {
          await emitTemplateError(page, error);
          await expect(page.getByRole("alert").locator("[lang]")).toHaveCount(error.original === null ? 0 : 1);
          const { height, seen, width, across } = await scrolled(page);
          expect(height).toBe(seen);
          expect(width).toBe(across);
        }
      });
    }

    test("a long reason is read to its end by scrolling it, with a dark bar", async ({ page }) => {
      await installFakeBackend(page);
      await page.goto("/");
      await expect(page.getByRole("button", { name: "Volume up" })).toBeVisible();
      await emitTemplateError(page, { ...broken, message: `${"`a` and `b` share a cell. ".repeat(60)}The \`end\`` });

      const { height, seen, width, across } = await scrolled(page);
      expect(height).toBeGreaterThan(seen);
      expect(width).toBe(across);
      const card = page.getByRole("alert");
      await expect(card.locator(".template-error-card__reason")).toHaveCSS("color-scheme", "dark");
      const end = card.locator("code").last();
      await expect(end).toHaveText("end");
      await expect(end).not.toBeInViewport();
      await card.locator(".template-error-card__reason").hover();
      await page.mouse.wheel(0, 5_000);
      await expect(end).toBeInViewport({ ratio: 1 });
    });
  });
}

test("the names in a reason are code, without their marks, and a mark without its pair stays", async ({ page }) => {
  await installFakeBackend(page);
  await page.goto("/");
  await expect(page.getByRole("button", { name: "Volume up" })).toBeVisible();
  await emitTemplateError(page, { ...broken, message: "components `a` and `b` share a ` cell", original: "`` is empty" });

  const card = page.getByRole("alert");
  await expect(card.locator("code")).toHaveText(["broken", "a", "b"]);
  await expect(card).toHaveText("broken did not loadcomponents a and b share a ` cell`` is emptyClose");
  // A line with a name in it is as tall as one without.
  const heights = await card
    .locator("p")
    .evaluateAll((lines) => lines.map((line) => [line.getBoundingClientRect().height, parseFloat(getComputedStyle(line).lineHeight)]));
  for (const [height, line] of heights) expect(Math.abs(height - line)).toBeLessThan(0.1);
});
