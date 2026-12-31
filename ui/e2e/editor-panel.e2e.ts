import { expect, type Locator, type Page, test } from "@playwright/test";

import type { EditTemplate } from "../src/adapters/panelApi";
import { NO_LOOK } from "../src/look";
import { calls, DEFAULT_EDITOR, type FakeOptions, installFakeBackend, TEN_LANGUAGES, THREE_DISPLAYS } from "./fakeBackend";
import { drawnWrong } from "./drawnWrong";
import { FOOT, footRoom } from "./footRoom";
import { giveWindow, resizeByHand, ROOMY, settled, type Size, sizeOf, SMALL, unreached } from "./windowSize";

// The template in small in the buttons, which is pressed, pulled and dragged on: how large it is for that, and that it is exact
// at any size.

/** What is left of a display of 1920 × 1080 for a window that takes all of it. */
const WHOLE: Size = { width: 1920, height: 1009 };
/** The least a button is easily pressed with. */
const LEAST = 24;

type Cells = [id: string, row: number, col: number, rowSpan?: number, colSpan?: number][];

/** The template of the tests with only a page, of `rows` × `cols` and those buttons, and `sidebar` of them in its sidebar. */
function shaped(rows: number, cols: number, cells: Cells, sidebar: number): EditTemplate {
  const { template } = DEFAULT_EDITOR;
  const [page] = template.pages;
  const [any] = template.buttons;
  const one = { ...any, tap: { kind: "keys" as const, keys: ["m"] }, longPress: null, doubleTap: null, shows: false, faces: [], look: NO_LOOK };
  return {
    ...template,
    pages: [{ ...page, rows, cols }],
    folders: [],
    buttons: [
      ...cells.map(([id, row, col, rowSpan = 1, colSpan = 1]) => ({ ...one, id, label: id, place: page.place, row, col, rowSpan, colSpan })),
      ...Array.from({ length: sidebar }, (_, row) => ({ ...one, id: `side_${row}`, label: `Side ${row}`, place: { kind: "sidebar" as const }, row, col: 0, rowSpan: 1, colSpan: 1 })),
    ],
  };
}

/** The cells of the first page of Night Shift. */
const NIGHT_SHIFT = shaped(4, 8, [
  ["browser", 0, 0, 4, 2], ["apps", 2, 2, 2], ["games", 2, 3, 2], ["windows", 2, 4, 2], ["media", 2, 5, 2],
  ["clock", 0, 6, 2], ["cpu", 0, 7], ["memory", 1, 7], ["down", 2, 6, 2], ["up", 2, 7, 2],
], 4);
/** And of `niebla`, a template of the users. */
const NIEBLA = shaped(2, 8, [["large", 0, 0, 2, 2], ["one", 0, 2], ["two", 0, 3], ["three", 1, 2]], 4);
const MANY = shaped(4, 10, [["one", 0, 0], ["two", 1, 5]], 4);
const TEMPLATES = { "Night Shift": NIGHT_SHIFT, Niebla: NIEBLA, "4 × 10": MANY };

/** Opens the buttons of `template`, on the display of 1920 × 480, in the language `tag`. */
async function open(page: Page, template: EditTemplate, tag = "de"): Promise<void> {
  const options: FakeOptions = {
    displays: THREE_DISPLAYS,
    saved: { monitor: THREE_DISPLAYS[2].id, fullScreen: true },
    editor: { template, limits: { maxSidebar: 6 } },
  };
  await installFakeBackend(page, { ...options, language: { offered: TEN_LANGUAGES, system: tag } });
  // From nothing: the same address with a hash would not be loaded again.
  await page.goto("about:blank");
  await page.goto(`/?lang=${tag}#settings`);
  await expect(page.locator(".settings-window__menu button")).toHaveCount(4);
  await settled(page);
  await page.locator(".settings-window__menu button").nth(2).click();
  await expect(small(page)).toBeVisible();
  await settled(page);
}

const small = (page: Page): Locator => page.locator(".editor-panel");
const box = async (one: Locator) => (await one.boundingBox())!;

/** The smallest there is to press in the small panel, across and down: of the page, of its gaps and of the sidebar. */
const smallest = (page: Page) =>
  small(page).evaluate((panel) => {
    const least = (selector: string) => {
      const all = [...panel.querySelectorAll(selector)].map((one) => one.getBoundingClientRect());
      if (all.length === 0) throw new Error(`there is no ${selector}`);
      return [Math.min(...all.map(({ width }) => width)), Math.min(...all.map(({ height }) => height))].map((side) => Math.round(side * 10) / 10);
    };
    return {
      buttons: least(".editor-panel__page .editor-panel__button"),
      gaps: least(".editor-panel__page .editor-panel__gap"),
      sidebar: least(".editor-panel__sidebar button"),
    };
  });

async function expectEasy(page: Page, what: string): Promise<void> {
  const all = await smallest(page);
  test.info().annotations.push({ type: "smallest", description: `${what}: ${JSON.stringify(all)}` });
  for (const [which, [width, height]] of Object.entries(all)) {
    expect.soft(width, `${what}: ${which}, across`).toBeGreaterThanOrEqual(LEAST);
    expect.soft(height, `${what}: ${which}, down`).toBeGreaterThanOrEqual(LEAST);
  }
}

for (const [name, template] of Object.entries(TEMPLATES)) {
  test(`every button and gap of the small panel is easily pressed as the window opens: ${name}`, async ({ page }) => {
    await giveWindow(page);
    await open(page, template);
    await expectEasy(page, `${name}, as it opens`);
    expect(await page.evaluate(drawnWrong)).toEqual([]);
    // Also with the pages in place of the card.
    await page.locator(".editor__pages").click();
    await settled(page);
    await expectEasy(page, `${name}, with the pages`);
  });

  test(`the column of the template takes most of the room there is to spare: ${name}`, async ({ page }) => {
    await giveWindow(page);
    await open(page, template);
    const before = { side: await box(page.locator(".editor__side")), main: await box(page.locator(".editor__main")), panel: await box(small(page)) };
    await resizeByHand(page, WHOLE);
    const after = { side: await box(page.locator(".editor__side")), main: await box(page.locator(".editor__main")), panel: await box(small(page)) };
    const [toSide, toMain] = [after.side.width - before.side.width, after.main.width - before.main.width];
    expect(toSide + toMain).toBeGreaterThan(500);
    expect(toSide).toBeGreaterThan(4 * toMain);
    expect(after.main.width, "the card has a width of its own").toBeLessThanOrEqual(640);
    // The small panel fills its column, and is as wide for its height as the real one.
    expect(after.panel.width).toBeGreaterThan(after.side.width - 32);
    expect(after.panel.width / after.panel.height).toBeCloseTo(1920 / 480, 1);
    await expectEasy(page, `${name}, maximized`);
    // And the names in the list have more of it.
    expect((await box(page.locator(".editor-list__name").first())).width).toBeGreaterThan(150);
    // The list has room, and scrolls by itself.
    expect((await box(page.locator(".editor-list"))).height).toBeGreaterThan(150);
    expect(await page.evaluate(drawnWrong)).toEqual([]);
  });
}

test("a panel taller than it is wide keeps its shape, and leaves the list its room", async ({ page }) => {
  await installFakeBackend(page, {
    displays: THREE_DISPLAYS.map((one, at) => (at === 2 ? { ...one, width: 600, height: 1000 } : one)),
    saved: { monitor: THREE_DISPLAYS[2].id, fullScreen: true },
    editor: { template: shaped(5, 3, [["one", 0, 0]], 3), limits: { maxSidebar: 6 } },
  });
  await page.setViewportSize(WHOLE);
  await page.goto("/#settings");
  await page.locator(".settings-window__menu button").nth(2).click();
  await expect(small(page)).toBeVisible();
  await settled(page);
  const { width, height } = await box(small(page));
  expect(width / height).toBeCloseTo(0.6, 1);
  expect(height).toBeGreaterThan(400);
  expect((await box(page.locator(".editor-list"))).height).toBeGreaterThanOrEqual(90);
  // In sight, with nothing scrolled to it.
  await expect(page.locator(".editor-list")).toBeInViewport({ ratio: 0.99 });
  expect(await page.locator(".editor__side").evaluate((side) => side.scrollHeight - side.clientHeight)).toBeLessThanOrEqual(0);
});

test("a template with many columns makes the window as wide as its buttons need", async ({ page }) => {
  await giveWindow(page);
  await open(page, shaped(4, 24, [["one", 0, 0]], 4));
  expect((await sizeOf(page)).width).toBeGreaterThan(1300);
  await expectEasy(page, "4 × 24");
});

test("with more than fit in the display they are as large as there is room for", async ({ page }) => {
  const room = { width: 1500, height: 1000 };
  await giveWindow(page, { room });
  // As Rust does, it is told how wide the window can be before it is.
  await page.addInitScript((most) => {
    type Internals = { invoke: (cmd: string, args?: { width: number }) => Promise<unknown> };
    document.addEventListener("DOMContentLoaded", () => {
      const its = (window as unknown as { __TAURI_INTERNALS__: Internals }).__TAURI_INTERNALS__;
      const { invoke } = its;
      its.invoke = async (cmd, args) => (cmd === "fit_settings_window" && args !== undefined && args.width > most ? most : invoke(cmd, args));
    });
  }, room.width);
  await open(page, shaped(4, 40, [["one", 0, 0]], 4));
  expect(await sizeOf(page)).toEqual({ width: room.width, height: expect.any(Number) });
  expect((await box(small(page))).width).toBeGreaterThan((await box(page.locator(".editor__side"))).width - 32);
  expect(await page.locator(".editor__columns").evaluate((one) => one.scrollWidth - one.clientWidth)).toBeLessThanOrEqual(0);
});

for (const size of [{ width: 1040, height: 660 }, SMALL]) {
  test(`all is reached at ${size.width} × ${size.height}, with the card and with the pages`, async ({ page }) => {
    await giveWindow(page, { opened: size, room: size });
    for (const template of [NIGHT_SHIFT, shaped(8, 10, [["one", 0, 0]], 5)]) {
      await open(page, template);
      for (const pane of ["the card", "the pages"]) {
        if (pane === "the pages") await page.locator(".editor__pages").click();
        await settled(page);
        expect(await page.evaluate(unreached), pane).toEqual([]);
        await expectEasy(page, `${size.width} × ${size.height}, ${pane}`);
        for (const one of [small(page).locator("button").first(), small(page).locator("button").last()]) {
          await one.scrollIntoViewIfNeeded();
          await expect(one).toBeInViewport({ ratio: 0.99 });
        }
      }
    }
  });
}

/** The middle of the cell `row`, `col` of the small panel, of a page of `rows` × `cols` with those gaps. */
async function cell(page: Page, [rows, cols]: [number, number], row: number, col: number) {
  const { x, y, width, height } = await box(page.locator(".editor-panel__page"));
  return { x: x + ((col + 0.5) / cols) * width, y: y + ((row + 0.5) / rows) * height };
}

async function drag(page: Page, from: { x: number; y: number }, to: { x: number; y: number }): Promise<void> {
  await page.mouse.move(from.x, from.y);
  await page.mouse.down();
  await page.mouse.move((from.x + to.x) / 2, (from.y + to.y) / 2, { steps: 4 });
  await page.mouse.move(to.x, to.y, { steps: 4 });
  await page.mouse.up();
}

const middle = async (one: Locator) => {
  const { x, y, width, height } = await box(one);
  return { x: x + width / 2, y: y + height / 2 };
};

for (const size of [{ width: 1040, height: 660 }, WHOLE, ROOMY]) {
  test(`a corner is pulled and a button is dragged to the cell that is pointed at, at ${size.width} × ${size.height}`, async ({ page }) => {
    await giveWindow(page, { opened: size, room: size });
    await open(page, shaped(4, 10, [["one", 0, 0]], 2), "en");
    const [one, corner] = [small(page).locator('[data-button="one"]'), small(page).locator("[data-corner]")];
    await one.click();
    const area = () => one.evaluate((button) => button.style.gridArea.replaceAll(/\s/g, ""));
    // It is easily taken, and leaves most of the button to take it by.
    const [its, whole] = [await box(corner), await box(one)];
    expect(Math.min(its.width, its.height)).toBeGreaterThanOrEqual(12);
    expect(its.width).toBeLessThanOrEqual(whole.width / 2 + 1);
    for (const [row, col] of [[3, 9], [1, 2], [2, 7], [0, 0]]) {
      await drag(page, await middle(corner), await cell(page, [4, 10], row, col));
      await expect.poll(area, `up to ${row}, ${col}`).toBe(`1/1/span${row + 1}/span${col + 1}`);
    }
    for (const [row, col] of [[3, 9], [0, 5], [2, 1]]) {
      const { x, y } = await box(one);
      await drag(page, { x: x + 6, y: y + 6 }, await cell(page, [4, 10], row, col));
      await expect.poll(area, `to ${row}, ${col}`).toBe(`${row + 1}/${col + 1}/span1/span1`);
    }
    expect((await calls(page)).length).toBeGreaterThan(0);
  });
}

test("the tabs of the card have their margin where they fit whole", async ({ page }) => {
  for (const [size, padding] of [[WHOLE, "10px"], [{ width: 1040, height: 660 }, "6px"]] as const) {
    await giveWindow(page, { opened: size, room: size });
    await open(page, NIGHT_SHIFT, "pl");
    await small(page).locator('[data-button="cpu"]').click();
    await expect(page.locator(".editor-gestures__one").first()).toHaveCSS("padding-left", padding);
    expect(await page.locator(".editor-gestures").evaluate((tabs) => tabs.scrollWidth - tabs.clientWidth)).toBeLessThanOrEqual(1);
  }
});

/** The letters of a name in the small panel, for the shorter side of its button, and whether it is cut. */
const nameOf = (page: Page, id: string) =>
  small(page).locator(`[data-button="${id}"]`).evaluate((button) => {
    const name = button.querySelector(".editor-panel__name")!;
    const letters = parseFloat(getComputedStyle(name).fontSize);
    const isCut = name.scrollWidth > name.clientWidth || name.scrollHeight > name.clientHeight + 2;
    return { letters, part: letters / Math.min(button.clientWidth, button.clientHeight), isCut };
  });

test("the names of the small panel are as large for their buttons as in the real one", async ({ page }) => {
  const LONG = "Gestionnaire des tâches";
  await giveWindow(page);
  await open(page, shaped(2, 8, [["large", 0, 0, 2, 2], [LONG, 0, 2], ["Volume down", 1, 2]], 4));
  // As it opens they are as small as can be read.
  expect((await nameOf(page, LONG)).letters).toBe(10);
  const lines = (id: string) => small(page).locator(`[data-button="${id}"] .editor-panel__name`).evaluate((name) => Math.round(name.getBoundingClientRect().height / 12));
  expect(await lines("Volume down"), "in one line, with no word broken").toBe(1);
  await resizeByHand(page, WHOLE);
  for (const id of [LONG, "Volume down"]) {
    const { letters, part, isCut } = await nameOf(page, id);
    expect(letters, id).toBeGreaterThan(16);
    // `.plinth-button__label` in panel.css: 14 % of the shorter side.
    expect(part, id).toBeCloseTo(0.14, 2);
    expect(isCut, `${id} is whole`).toBe(false);
  }
  // Up to 48 px in the real one, which is drawn at a part of its size here.
  const scale = (await box(small(page))).width / 1920;
  expect(Math.abs((await nameOf(page, "large")).letters - Math.min(48 * scale, 0.14 * ((await box(small(page).locator('[data-button="large"]'))).height - 2)))).toBeLessThan(1);
  // On a lower button they are not less than can be read, nor than the template says.
  await open(page, NIGHT_SHIFT);
  expect((await nameOf(page, "cpu")).letters).toBeGreaterThanOrEqual(10);
});

test("the foot of the letters of a name is seen in the small panel, over a picture too", async ({ page }) => {
  const PICTURE = { kind: "file", path: "images/apps.svg" } as const;
  const template = shaped(2, 8, [["Apps", 0, 0, 2, 2], ["Copy", 0, 2], ["Paper", 1, 2]], 0);
  const buttons = template.buttons.map((one) => (one.id === "Paper" ? one : { ...one, look: { ...one.look, image: PICTURE } }));
  await giveWindow(page);
  await installFakeBackend(page, {
    displays: THREE_DISPLAYS,
    saved: { monitor: THREE_DISPLAYS[2].id, fullScreen: true },
    editor: { template: { ...template, buttons }, limits: { maxSidebar: 6 }, images: { [PICTURE.path]: { uri: "data:image/svg+xml;base64,PHN2ZyB4bWxucz0iaHR0cDovL3d3dy53My5vcmcvMjAwMC9zdmciIHZpZXdCb3g9IjAgMCA4IDgiLz4=", mask: false } } },
  });
  await page.goto("/#settings");
  await page.locator(".settings-window__menu button").nth(2).click();
  await expect(small(page).locator(".editor-panel__image")).toHaveCount(2);
  for (const size of ["as it opens", "maximized"]) {
    const rooms = await footRoom(small(page).locator(".editor-panel__name"));
    expect(rooms).toHaveLength(3);
    for (const { text, room } of rooms) expect.soft(room, `${text}, ${size}`).toBeGreaterThanOrEqual(FOOT);
    await resizeByHand(page, WHOLE);
  }
});

test("the icons of the small panel grow with their buttons, up to the same as in the real one", async ({ page }) => {
  const template = shaped(2, 8, [["Up", 0, 0, 2, 1], ["Down", 0, 1]], 0);
  const [{ look }] = DEFAULT_EDITOR.template.buttons;
  await giveWindow(page);
  await open(page, { ...template, buttons: template.buttons.map((one) => ({ ...one, look: { ...one.look, icon: look.icon } })) });
  const icon = (id: string) => box(small(page).locator(`[data-button="${id}"] .editor-panel__icon`));
  // The whole of a display of 5120 × 1440: the small panel is larger than the real one, of 1920.
  await resizeByHand(page, { width: 5120, height: 1369 });
  const scale = (await box(small(page))).width / 1920;
  expect(scale).toBeGreaterThan(1.5);
  for (const id of ["Up", "Down"]) {
    const button = await box(small(page).locator(`[data-button="${id}"]`));
    const side = Math.min(button.width, button.height);
    const { width } = await icon(id);
    expect(width / side, id).toBeGreaterThan(0.3);
    expect(width, id).toBeLessThanOrEqual(160 * scale + 1);
  }
});

test("the sidebar is measured by the small panel, and not by its column", async ({ page }) => {
  await installFakeBackend(page, {
    displays: THREE_DISPLAYS.map((one, at) => (at === 2 ? { ...one, width: 480, height: 1920 } : one)),
    saved: { monitor: THREE_DISPLAYS[2].id, fullScreen: true },
    editor: { template: shaped(4, 6, [["one", 0, 0]], 3), limits: { maxSidebar: 6 } },
  });
  // Wide and low: the small panel is much narrower than its column.
  await page.setViewportSize({ width: 2500, height: 620 });
  await page.goto("/#settings");
  await page.locator(".settings-window__menu button").nth(2).click();
  await expect(small(page)).toBeVisible();
  await settled(page);
  expect((await box(small(page))).width).toBeLessThan(400);
  await expectEasy(page, "upright, in a wide and low window");
});

test("a page of one row is easily pressed, with a long sidebar and with a short one", async ({ page }) => {
  await giveWindow(page);
  for (const sidebar of [0, 1, 5]) {
    await open(page, shaped(1, 8, [["one", 0, 0], ["wide", 0, 3, 1, 3]], sidebar));
    await expectEasy(page, `one row, ${sidebar} in the sidebar`);
    expect(await page.evaluate(drawnWrong)).toEqual([]);
    await resizeByHand(page, WHOLE);
    await expectEasy(page, `one row, ${sidebar} in the sidebar, maximized`);
    expect((await box(small(page))).width / (await box(small(page))).height).toBeCloseTo(4, 1);
    await giveWindow(page);
  }
});

test("nothing is lost as the window changes its size: neither the button chosen, nor what is being written, nor the focus", async ({ page }) => {
  await giveWindow(page);
  await open(page, NIGHT_SHIFT, "en");
  const [chosen, name] = [small(page).locator('[data-button="games"]'), page.locator(".editor__name")];
  await chosen.click();
  await name.click();
  await page.keyboard.press("End");
  await page.keyboard.type(" of mine");
  const sizes = [WHOLE, { width: 1040, height: 660 }, SMALL, WHOLE];
  for (const [at, size] of sizes.entries()) {
    await resizeByHand(page, size);
    await expect(name, `${size.width}`).toBeFocused();
    await expect(chosen).toHaveAttribute("aria-pressed", "true");
    // It is written on where it was left.
    await page.keyboard.type(String(at));
    await expect(name).toHaveValue(`games of mine${"0123".slice(0, at + 1)}`);
  }
  // And with the focus in the small panel, what its keys do too.
  await chosen.focus();
  for (const size of sizes) {
    await resizeByHand(page, size);
    await expect(chosen, `${size.width}`).toBeFocused();
  }
  await page.keyboard.press("Control+Shift+ArrowUp");
  await expect.poll(() => chosen.evaluate((one) => one.style.gridArea.replaceAll(/\s/g, ""))).toBe("3/4/span1/span1");
});
