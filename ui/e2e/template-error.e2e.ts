import { expect, type Page, test } from "@playwright/test";

import { calls, emitReadings, emitTemplateError, game, installFakeBackend, TEN_LANGUAGES } from "./fakeBackend";
import maxTheme from "../src/testing/fixtures/max-theme.json" with { type: "json" };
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

/** With the panel off it is told to Plinth settings: the panel is hidden, and would have the card when it is back. */
test("what is told to Plinth settings is not waiting on the panel", async ({ page }) => {
  await installFakeBackend(page, { saved: { onScreen: false } });
  await page.goto("/");
  await expect(page.getByRole("button", { name: "Volume up" })).toBeVisible();

  await emitTemplateError(page, launchers, "settings");
  // Told after it, and on screen: whatever came of the other one is there by now.
  await emitReadings(page, { volume_up: "Louder" });
  await expect(page.getByRole("button", { name: "Louder" })).toBeVisible();
  const alert = page.getByRole("alert");
  await expect(alert).toHaveCount(0);

  // What is told to the panel is.
  await emitTemplateError(page, broken, "main");
  await expect(alert).toContainText("broken did not load");
  await alert.getByRole("button", { name: "Close" }).click();
  await expect(alert).toHaveCount(0);
});

test("with the panel off Plinth settings say what is told to them", async ({ page }) => {
  await installFakeBackend(page, { saved: { onScreen: false } });
  await page.goto("/#settings");
  await expect(page.getByRole("combobox", { name: "Template" })).toBeVisible();
  await expect
    .poll(async () => (await calls(page)).filter(({ cmd, args }) => cmd === "plugin:event|listen" && (args as { event: string }).event === "template-error").length)
    .toBeGreaterThan(0);

  await emitTemplateError(page, broken, "settings");
  await expect(page.getByRole("alert")).toContainText("broken did not load");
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

const presses = async (page: Page) =>
  (await calls(page)).filter(({ cmd }) => cmd === "press").map(({ args }) => (args as { componentId: string }).componentId);

test("with the card open on a touch screen, a key it does not cover is sent", async ({ page }) => {
  await page.setViewportSize({ width: 1920, height: 480 });
  await installFakeBackend(page);
  await page.goto("/");
  await expect(page.getByRole("button", { name: "Volume up" })).toBeVisible();
  await emitTemplateError(page, broken);
  const card = page.getByRole("alert");
  // As wide as it gets, so it covers the most.
  expect((await card.boundingBox())!.width).toBe(840);

  // Playwright's own click would look for a place that is free: this one is a point of the key at the left of the card.
  const key = (await page.getByRole("button", { name: "Volume up" }).boundingBox())!;
  const at = { x: key.x + 40, y: key.y + key.height / 2 };
  expect(at.x).toBeLessThan((await card.boundingBox())!.x);
  await page.mouse.click(at.x, at.y);
  await expect.poll(() => presses(page)).toEqual(["volume_up"]);
  await expect(card).toBeVisible();
});

test("the card takes the touches on it, and lets through those at 4px of its edges", async ({ page }) => {
  await page.setViewportSize({ width: 1920, height: 480 });
  // One key under all of the card and around it.
  await installFakeBackend(page, { pages: [[game("wide", "Wide", 0, 0)]] });
  await page.goto("/");
  await expect(page.getByRole("button", { name: "Wide" })).toBeVisible();
  await emitTemplateError(page, broken);
  const { x, y, width, height } = (await page.getByRole("alert").boundingBox())!;
  const middle = { x: x + width / 2, y: y + height / 2 };

  // Inside, at each edge but the right one, where Close is.
  for (const [left, top] of [[x + 4, middle.y], [middle.x, y + 4], [middle.x, y + height - 4]]) await page.mouse.click(left, top);
  expect(await presses(page)).toEqual([]);
  // Outside: its layer covers the window, and takes nothing.
  for (const [left, top] of [[x - 4, middle.y], [x + width + 4, middle.y], [middle.x, y + height + 4]]) await page.mouse.click(left, top);
  await expect.poll(() => presses(page)).toEqual(["wide", "wide", "wide"]);
  await expect(page.getByRole("alert")).toBeVisible();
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

    // Its last letter is reached with the wheel, and Close is still there. The pointer goes over the text by hand:
    // `hover` would scroll by itself. It used to go just over Close, which was under the text: now it is beside it.
    const [text, button] = [(await card.locator(".template-error-card__reason").boundingBox())!, (await close.boundingBox())!];
    expect(text.x + text.width).toBeLessThanOrEqual(button.x);
    expect(button.y).toBeLessThan(text.y + text.height);
    await page.mouse.move(text.x + text.width / 2, text.y + text.height / 2);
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
    // Only the reason moves: the title stays.
    await expect(card.locator(".template-error-card__title")).toBeInViewport({ ratio: 1 });

    await close.click();
    await expect(card).toHaveCount(0);
  });
}

/** A name of 80 letters: with the largest type it has more lines than the card has room for. */
const LONG_NAME = "GAMES MAMMOTH WARBAND WOW MAIN MAMMOTH WARBAND WOW MAIN MAMMOTH WARBAND WOW MAIN";

for (const [width, height] of [
  [900, 300],
  [1536, 384],
  [1920, 480],
  // Close goes under the words.
  [320, 480],
]) {
  test(`with the largest type and a long name, a long reason is read to its end at ${width} × ${height}`, async ({ page }) => {
    await page.setViewportSize({ width, height });
    await installFakeBackend(page, { theme: maxTheme });
    await page.goto("/");
    await expect(page.getByRole("button", { name: "Volume up" })).toBeAttached();
    await emitTemplateError(page, { name: LONG_NAME, message: `${"unknown key `name` in it ".repeat(16)}The \`end\``, original: null });

    const card = page.getByRole("alert");
    const [title, reason] = [card.locator(".template-error-card__title"), card.locator(".template-error-card__reason")];
    // The title ends in dots in its third line, before it takes the room of the reason, which has a line of 24px letters at least.
    expect(await title.evaluate((text) => Math.round(text.clientHeight / parseFloat(getComputedStyle(text).lineHeight)))).toBe(3);
    await expect(title).toBeInViewport({ ratio: 1 });
    await expect(reason).toBeInViewport({ ratio: 1 });
    await expect(card.getByRole("button")).toBeInViewport({ ratio: 1 });
    expect((await reason.boundingBox())!.height).toBeGreaterThanOrEqual(30);

    const end = card.locator("code").last();
    await expect(end).toHaveText("end");
    await expect(end).not.toBeInViewport();
    await reason.hover();
    await page.mouse.wheel(0, 5_000);
    await expect(end).toBeInViewport({ ratio: 1 });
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

/**
 * The scales Windows offers, and letters under, between and over the 16px and 24px the card keeps them in: letters
 * taller than their line overflow it. It used to be the theme's lines that changed here; the card now has its own, of
 * 1.25, so what changes is how large the letters on them are.
 */
for (const scale of [1, 1.25, 1.5, 1.75, 2, 2.5]) {
  test.describe(`at a scale of ${scale * 100} %`, () => {
    test.use({ deviceScaleFactor: scale });

    for (const [letters, drawn] of [
      ["12px", "16px"],
      ["19px", "19px"],
      ["48px", "24px"],
    ]) {
      test(`a short reason has nothing to scroll, with letters of ${letters}`, async ({ page }) => {
        await installFakeBackend(page, { theme: { ...defaultTheme.vars, "--plinth-font-label-size": letters } });
        await page.goto("/");
        await expect(page.getByRole("button", { name: "Volume up" })).toBeVisible();
        for (const error of [broken, { ...broken, original: "`a` and `b` share a cell" }]) {
          await emitTemplateError(page, error);
          await expect(page.getByRole("alert").locator("[lang]")).toHaveCount(error.original === null ? 0 : 1);
          await expect(page.locator(".template-error-card__message")).toHaveCSS("font-size", drawn);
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

/**
 * Letters as tall as those of Segoe UI, that of Windows, on any computer: 1.079 of their size over the line they stand
 * on and 0.251 under it, more than the 1.25 of a line of the card. What is under the last line is what would scroll.
 */
const AS_TALL_AS_SEGOE = `
  @font-face {
    font-family: TallAsSegoe;
    src: local("Segoe UI"), local("Arial"), local("Liberation Sans"), local("DejaVu Sans"), local("Helvetica");
    ascent-override: 107.9%;
    descent-override: 25.1%;
    line-gap-override: 0%;
  }`;

for (const scale of [1, 1.5, 2]) {
  test.describe(`with letters as tall as those of Windows, at a scale of ${scale * 100} %`, () => {
    test.use({ deviceScaleFactor: scale });

    for (const letters of ["16px", "19px", "24px"]) {
      test(`the room under a short reason keeps it from scrolling, at ${letters}`, async ({ page }) => {
        await installFakeBackend(page, {
          theme: { ...defaultTheme.vars, "--plinth-font-label-size": letters, "--plinth-font-label-family": "TallAsSegoe" },
        });
        await page.goto("/");
        await page.addStyleTag({ content: AS_TALL_AS_SEGOE });
        await expect(page.getByRole("button", { name: "Volume up" })).toBeVisible();
        for (const error of [broken, { ...broken, original: "`a` and `b` share a cell" }]) {
          await emitTemplateError(page, error);
          await expect(page.getByRole("alert").locator("[lang]")).toHaveCount(error.original === null ? 0 : 1);
          await page.evaluate(() => document.fonts.ready);
          // They are those, or this would say nothing: the box of the letters is taller than their line.
          const letter = await page.locator(".template-error-card__message").evaluate((message) => {
            const range = document.createRange();
            range.selectNodeContents(message.firstChild!);
            return range.getClientRects()[0].height / parseFloat(getComputedStyle(message).fontSize);
          });
          expect(letter).toBeGreaterThan(1.28);
          const { height, seen } = await scrolled(page);
          expect(height).toBe(seen);
        }
      });
    }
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
