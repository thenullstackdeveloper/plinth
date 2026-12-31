import { expect, test, type Page } from "@playwright/test";

import { calls, emitTemplateError, type FakeOptions, game, installFakeBackend, REPEAT_TEMPLATE } from "./fakeBackend";
import { box } from "./gestures";
import defaultTheme from "../src/testing/fixtures/themes/default.json" with { type: "json" };

test.use({ hasTouch: true });

const REASON = "chrome could not be opened: The system cannot find the file specified. (0x80070002)";

/** A page of `rows` rows of `cols` keys, `r0c0` first, each named by its cell. */
function keysOf(rows: number, cols: number) {
  return Array.from({ length: rows * cols }, (_, i) => {
    const [row, col] = [Math.floor(i / cols), i % cols];
    return game(`r${row}c${col}`, `Key ${row} ${col}`, row, col);
  });
}

/** The box of every key, empty slot and sidebar button, and of the page and the sidebar. */
function boxes(page: Page) {
  return page.evaluate(() =>
    [...document.querySelectorAll(".plinth-button, .plinth-slot, .page, .sidebar")].map((el) => {
      const { x, y, width, height } = el.getBoundingClientRect();
      return [el.className, x, y, width, height];
    }),
  );
}

const pressed = async (page: Page) =>
  (await calls(page)).filter((c) => c.cmd === "press").map((c) => (c.args as { componentId: string }).componentId);

/** Both layouts, with keys of 80px and with the smallest there are, in as many rows as fit. */
const grids: [string, NonNullable<FakeOptions["grid"]>, number][] = [
  ["fixed keys", { cols: 8, rows: 3, keySize: 80, mode: "fixed" }, 3],
  ["Fill screen", { cols: 8, rows: 3, keySize: 80, mode: "fill" }, 3],
  ["the smallest fixed keys", { cols: 10, rows: 4, keySize: 64, mode: "fixed" }, 4],
  ["the smallest keys that fill the screen", { cols: 10, rows: 4, keySize: 64, mode: "fill" }, 4],
];

for (const [name, grid, rows] of grids) {
  test(`the error strip moves and resizes no key: ${name}`, async ({ page }) => {
    await installFakeBackend(page, { grid, pages: [keysOf(rows, 6)], failPress: { componentId: "r0c0", error: REASON } });
    await page.goto("/");
    const key = page.getByRole("button", { name: "Key 0 0" });
    await expect(key).toBeVisible();
    const before = await boxes(page);
    expect(before.length).toBeGreaterThan(rows * 6 + 3);

    await key.click();
    await expect(page.getByRole("alert")).toBeVisible();
    expect(await boxes(page)).toEqual(before);
  });

  for (const side of ["left", "right"] as const) {
    test(`very long texts cover at most one row and never the sidebar on the ${side}: ${name}`, async ({ page }) => {
      const label = "A very long label ".repeat(20).trim();
      const [first, ...rest] = keysOf(rows, 6);
      await installFakeBackend(page, {
        grid,
        sidebarSide: side,
        pages: [[{ ...first, label }, ...rest]],
        // The largest type and border a theme can ask for.
        theme: {
          ...defaultTheme.vars,
          "--plinth-font-label-size": "48px",
          "--plinth-font-label-line-height": "1.6",
          "--plinth-size-button-border-width": "4px",
        },
        failPress: { componentId: "r0c0", error: "A very long reason. ".repeat(40) },
      });
      await page.goto("/");
      await page.getByRole("button", { name: label }).click();

      const alert = page.getByRole("alert");
      const strip = await box(alert);
      for (const line of await alert.locator("p").all()) {
        expect((await box(line)).height).toBe(20);
        expect(await line.evaluate((el) => el.scrollWidth > el.clientWidth)).toBe(true);
      }
      // Inside the page, so inside the window and off the sidebar.
      const area = await box(page.getByRole("region", { name: "Page" }));
      expect(strip.x).toBeGreaterThanOrEqual(area.x);
      expect(strip.x + strip.width).toBeLessThanOrEqual(area.x + area.width);
      expect(strip.y + strip.height).toBeLessThanOrEqual(page.viewportSize()!.height);
      const covered = new Set<number>();
      for (let row = 0; row < rows; row++) {
        const b = await box(page.getByRole("button", { name: `Key ${row} 1` }));
        if (b.y < strip.y + strip.height && strip.y < b.y + b.height) covered.add(row);
      }
      expect([...covered]).toEqual([rows - 1]);
    });
  }
}

for (const how of ["mouse", "finger"] as const) {
  test(`a tap with the ${how} dismisses the error and does not press the key under it`, async ({ page }) => {
    await installFakeBackend(page, { pages: [keysOf(3, 6)], failPress: { componentId: "r0c0", error: REASON } });
    await page.goto("/");
    await page.getByRole("button", { name: "Key 0 0" }).click();
    const alert = page.getByRole("alert");
    await expect(alert).toBeVisible();

    const under = await box(page.getByRole("button", { name: "Key 2 2" }));
    const strip = await box(alert);
    const at = [under.x + under.width / 2, strip.y + strip.height / 2] as const;
    expect(at[1]).toBeGreaterThan(under.y);
    const tap = () => (how === "mouse" ? page.mouse.click(...at) : page.touchscreen.tap(...at));
    await tap();
    await expect(alert).toHaveCount(0);
    // Past the clicks a browser makes up after a touch.
    await page.waitForTimeout(300);
    expect(await pressed(page)).toEqual(["r0c0"]);
    // With the strip gone, the same tap presses that key.
    await tap();
    await expect.poll(() => pressed(page)).toEqual(["r0c0", "r2c2"]);
  });
}

test("lifting off the key that failed keeps the error, and the next press takes it away", async ({ page }) => {
  await installFakeBackend(page, { ...REPEAT_TEMPLATE, failPress: { componentId: "zoom", error: REASON } });
  await page.goto("/");
  await page.getByRole("button", { name: "Zoom" }).tap();
  await expect.poll(async () => (await calls(page)).some((c) => c.cmd === "touch_ended")).toBe(true);
  expect((await calls(page)).some((c) => c.cmd === "release_press")).toBe(true);
  await expect(page.getByRole("alert")).toContainText('"Zoom" did not work');

  await page.getByRole("button", { name: "Volume up" }).tap();
  await expect(page.getByRole("alert")).toHaveCount(0);
});

test("the quit dialog and the template card cover the error strip, and Quit stays at hand", async ({ page }) => {
  await installFakeBackend(page, { failPress: { componentId: "volume_up", error: REASON } });
  await page.goto("/");
  await page.getByRole("button", { name: "Volume up" }).click();
  const strip = page.locator(".error-strip");
  await expect(strip).toBeVisible();
  const b = await box(strip);
  const onTop = () =>
    page.evaluate(([x, y]) => document.elementFromPoint(x, y)?.className ?? "", [b.x + 4, b.y + b.height / 2]);
  expect(await onTop()).toBe("error-strip");

  await page.getByRole("button", { name: "Quit" }).click();
  await expect(page.getByRole("alertdialog")).toBeVisible();
  expect(await onTop()).toBe("panel-dialog-layer");
  // It takes no answer for the time of a double tap.
  await page.waitForTimeout(360);
  await page.getByRole("button", { name: "Cancel" }).click();
  await expect(strip).toBeVisible();

  // A card as tall as the window reaches the strip, and is painted over it.
  await emitTemplateError(page, { name: "broken", message: "line\n".repeat(60), original: null });
  const card = await box(page.locator(".template-error-card"));
  expect(card.y + card.height).toBeGreaterThan(b.y);
  const top = await page.evaluate(
    ([x, y]) => document.elementFromPoint(x, y)?.closest(".template-error-card, .error-strip")?.className,
    [card.x + card.width / 2, b.y + b.height / 2],
  );
  expect(top).toBe("template-error-card");
});
