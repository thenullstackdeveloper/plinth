import { expect, type Locator, type Page, test } from "@playwright/test";

import { drawnWrong } from "./drawnWrong";
import { contrastProblems, DEFAULT_EDITOR, emitPanelChanged, emitSettingsRoom, type FakeOptions, installFakeBackend, TEN_LANGUAGES, THREE_DISPLAYS } from "./fakeBackend";
import { giveWindow, OPENED, resizeByHand, settled, type Size, sizeOf, sizesAsked, SMALL, unreached } from "./windowSize";

// How the window of Plinth settings is asked for: `useWindowFitsContent`. That it is as large as what is in it needs is looked
// at in `window.e2e.ts`, and with each section.

const FULL: FakeOptions = { displays: THREE_DISPLAYS, contrast: contrastProblems(12) };

async function open(page: Page, tag = "en", options: FakeOptions = FULL): Promise<void> {
  await installFakeBackend(page, { ...options, language: { offered: TEN_LANGUAGES, system: tag } });
  await page.goto(`/?lang=${tag}#settings`);
  await expect(page.locator(".settings-window__menu button")).toHaveCount(5);
}

const goTo = (page: Page, nth: number) => page.locator(".settings-window__menu button").nth(nth).click();

/**
 * As Rust does with a display `room.width` wide: the first time it is asked for more it changes nothing and says how wide the
 * window can be.
 */
async function tellTheWidth(page: Page, room: Size): Promise<void> {
  await page.addInitScript((most) => {
    // Here the display is as large as the page; a real one does not change with its windows.
    for (const side of ["availWidth", "availHeight"]) Object.defineProperty(screen, side, { value: 1400 });
    type Internals = { invoke: (cmd: string, args?: { width: number }) => Promise<unknown> };
    const its = window as unknown as { __TAURI_INTERNALS__: Internals };
    const { invoke } = its.__TAURI_INTERNALS__;
    its.__TAURI_INTERNALS__.invoke = async (cmd, args) => {
      if (cmd !== "fit_settings_window" || args === undefined || args.width <= most) return invoke(cmd, args);
      const told = window as unknown as { told?: number[] };
      told.told = [...(told.told ?? []), args.width];
      return most;
    };
  }, room.width);
}

test("told of less width than it needs, it asks once for the height it takes in it", async ({ page }) => {
  const room = { width: 1080, height: 1361 };
  await giveWindow(page, { room });
  await installFakeBackend(page, { ...FULL, language: { offered: TEN_LANGUAGES, system: "ru" } });
  await tellTheWidth(page, room);
  await page.goto("/?lang=ru#settings");
  await settled(page);
  const told = () => page.evaluate(() => (window as unknown as { told: number[] }).told);
  expect(await told(), "it asked for more").toHaveLength(1);
  const asked = await sizesAsked(page);
  expect(asked, "and then for what there is").toHaveLength(1);
  expect(asked[0].width).toBeLessThanOrEqual(room.width);
  expect(await sizeOf(page)).toEqual(asked[0]);
  // The height is that of this width: nothing scrolls, and nothing is left over.
  expect(await page.evaluate(drawnWrong)).toEqual([]);

  // It is not asked for more than there is again.
  await goTo(page, 2);
  await settled(page);
  await goTo(page, 0);
  await settled(page);
  expect(await told()).toHaveLength(1);
});

test("it asks for its size as it opens, also when it has all it needs, for the window to be shown", async ({ page }) => {
  const room = { width: 2000, height: 1300 };
  await giveWindow(page, { opened: room, room });
  await open(page);
  await settled(page);
  expect(await sizesAsked(page)).toEqual([room]);
  await goTo(page, 2);
  await settled(page);
  expect(await sizesAsked(page), "and no more").toHaveLength(1);
});

test("the window is not changed while the mouse is down: what is pressed stays under it", async ({ page }) => {
  await giveWindow(page, { opened: SMALL });
  await open(page, "en", { displays: THREE_DISPLAYS });
  await settled(page);
  const before = (await sizesAsked(page)).length;
  const size = await sizeOf(page);

  const buttons = (await page.locator(".settings-window__menu button").nth(0).boundingBox())!;
  await page.mouse.move(buttons.x + 10, buttons.y + 10);
  await page.mouse.down();
  // What the panel says changes meanwhile, and takes more.
  await page.evaluate(() => {
    const more = document.createElement("div");
    more.style.height = "900px";
    document.querySelector(".settings-window__options")!.append(more);
  });
  await settled(page);
  expect((await sizesAsked(page)).length).toBe(before);
  expect(await sizeOf(page)).toEqual(size);

  await page.mouse.up();
  await settled(page);
  expect((await sizesAsked(page)).length).toBe(before + 1);
  expect((await sizeOf(page)).height).toBeGreaterThan(size.height);
});

/** The end of a press that opens the list of a `select` may be of the window of the list, and never come to the page. */
const loseTheEnd = (page: Page) =>
  page.addInitScript(() => {
    for (const end of ["pointerup", "mouseup"]) {
      window.addEventListener(end, (event) => event.target instanceof HTMLSelectElement && event.stopImmediatePropagation(), true);
    }
  });

for (const isLost of [false, true]) {
  test(`what is chosen in a list with the mouse makes the window grow, ${isLost ? "with the end of the press lost" : "as it comes"}`, async ({ page }) => {
    if (isLost) await loseTheEnd(page);
    await giveWindow(page);
    // From German to Polish, which takes more.
    await open(page, "de", { displays: THREE_DISPLAYS });
    await settled(page);
    const before = await sizeOf(page);
    const list = page.locator(".settings-window__language select");
    await list.click();
    for (const letter of "Pol") await page.keyboard.press(letter);
    await page.keyboard.press("Enter");
    await expect(page.locator("html")).toHaveAttribute("lang", "pl");
    await settled(page);
    expect((await sizeOf(page)).width).toBeGreaterThan(before.width);
    expect(await page.evaluate(drawnWrong)).toEqual([]);
  });
}

test("a list that is closed with nothing chosen does not keep the window as it is", async ({ page }) => {
  await loseTheEnd(page);
  await giveWindow(page);
  await open(page, "en", { displays: THREE_DISPLAYS });
  await settled(page);
  const { height } = await sizeOf(page);
  await page.locator(".settings-window__language select").click();
  await page.keyboard.press("Escape");
  await emitPanelChanged(page, { contrast: contrastProblems(12) });
  // The mouse goes by.
  await page.mouse.move(300, 300);
  await settled(page);
  expect((await sizeOf(page)).height).toBeGreaterThan(height);
});

test("told that there may be more room, it asks again for what it needs, once, and not for a size of the user", async ({ page }) => {
  await giveWindow(page, { room: OPENED });
  await open(page);
  await settled(page);
  expect(await sizeOf(page)).toEqual(OPENED);
  const asked = await sizesAsked(page);
  // On a larger display, or restored.
  await giveWindow(page);
  await emitSettingsRoom(page);
  await settled(page);
  expect(await sizesAsked(page)).toEqual([...asked, asked.at(-1)]);
  expect(await sizeOf(page)).toEqual(asked.at(-1));
  expect(await page.evaluate(drawnWrong)).toEqual([]);

  // Told again, nothing changes; and one of the user stays as it is.
  await emitSettingsRoom(page);
  await settled(page);
  expect(await sizeOf(page)).toEqual(asked.at(-1));
  await resizeByHand(page, OPENED);
  await emitSettingsRoom(page);
  await settled(page);
  expect(await sizeOf(page)).toEqual(OPENED);
});

test("it asks again once it can hear that there is more room, for what was told before it could, and with the focus back", async ({ page }) => {
  // It listens late, as when the window takes a while to open.
  await page.addInitScript(() => {
    document.addEventListener("DOMContentLoaded", () => {
      type Internals = { invoke: (cmd: string, args?: { event?: string }) => Promise<unknown> };
      const its = window as unknown as { __TAURI_INTERNALS__: Internals; hear: () => void };
      const { invoke } = its.__TAURI_INTERNALS__;
      const heard = new Promise<void>((done) => (its.hear = done));
      its.__TAURI_INTERNALS__.invoke = async (cmd, args) => {
        if (cmd === "plugin:event|listen" && args?.event === "settings-room") await heard;
        return invoke(cmd, args);
      };
    });
  });
  await giveWindow(page, { room: OPENED });
  await open(page);
  await settled(page);
  const [asked, ...others] = await sizesAsked(page);
  expect(others).toEqual([]);
  // There is more, and it is told when nobody hears it.
  await giveWindow(page);
  await emitSettingsRoom(page);
  await settled(page);
  expect(await sizesAsked(page)).toEqual([asked]);
  await page.evaluate(() => (window as unknown as { hear: () => void }).hear());
  await settled(page);
  expect(await sizesAsked(page)).toEqual([asked, asked]);
  expect(await sizeOf(page)).toEqual(asked);

  await page.evaluate(() => void window.dispatchEvent(new Event("focus")));
  await settled(page);
  expect((await sizesAsked(page)).length).toBe(3);
  expect(await sizeOf(page), "and nothing changes for it").toEqual(asked);
});

test("the page is left as it was once it has been measured", async ({ page }) => {
  // With no room it is measured each time, and what is scrolled stays where it is.
  await giveWindow(page, { opened: OPENED, room: OPENED });
  await open(page);
  await settled(page);
  const options = page.locator(".settings-window__options");
  // To its end: in the widths that are tried there is less to scroll. The browser may put it back itself, by what is in sight.
  await options.evaluate((one: HTMLElement) => {
    one.style.overflowAnchor = "none";
    one.scrollTo(0, one.scrollHeight);
  });
  const at = await options.evaluate(({ scrollTop }) => scrollTop);
  expect(at).toBeGreaterThan(0);
  await page.evaluate(() => document.querySelector(".settings-window__where")!.append(" "));
  await settled(page);
  expect(await options.evaluate(({ scrollTop }) => scrollTop)).toBe(at);
  expect(await page.locator("main").evaluate((main) => main.style.width)).toBe("");
});

test("what no width mends does not make the window wider", async ({ page }) => {
  await giveWindow(page);
  await open(page, "en", { displays: THREE_DISPLAYS });
  await settled(page);
  const { width } = await sizeOf(page);
  await page.evaluate(() => {
    const name = document.createElement("p");
    name.className = "settings-window__title";
    name.textContent = "A name with no end ".repeat(60);
    document.querySelector(".settings-window__options")!.append(name);
  });
  await settled(page);
  expect((await sizeOf(page)).width).toBe(width);
});

/** The button of the map with a macro of sixteen steps, something wrong in it and a state, so the card has all it can. */
const FULL_CARD: FakeOptions = {
  displays: THREE_DISPLAYS,
  editor: {
    template: {
      ...DEFAULT_EDITOR.template,
      buttons: DEFAULT_EDITOR.template.buttons.map((one) =>
        one.id !== "map"
          ? one
          : { ...one, shows: true, labelLanguage: "es", changesEveryLanguage: true, longPress: null, doubleTap: null, faces: [{ value: "on", label: null, labelLanguage: null, tap: null, look: one.look }], tap: { kind: "steps" as const, steps: Array.from({ length: 16 }, () => ({ kind: "keys" as const, keys: ["a"], holdMs: null })) } },
      ),
    },
    problem: { message: "That key is not one Plinth sends. ".repeat(4), original: null, reason: "bad-keys", button: "map", face: null, gesture: "tap", step: null, place: null, folder: null },
  },
};

test("in a small window what is said in the card goes over none of its buttons, and it ends with room under it", async ({ page }) => {
  // Lower than that of a small display, for the list of steps to have given way as much as it can.
  const low = { width: SMALL.width, height: 480 };
  await giveWindow(page, { opened: low, room: low });
  await open(page, "ru", FULL_CARD);
  await goTo(page, 2);
  await page.locator('.editor-panel [data-button="map"]').click();
  await page.locator(".editor__name").fill("Map 2");
  await expect(page.locator(".editor-card .editor__problem")).toBeVisible();
  await settled(page);
  expect(await page.evaluate(unreached), "what it does").toEqual([]);
  const [last, said] = [".editor__copy", ".editor-card .editor__problem"].map((one) => page.locator(one).evaluate((box) => box.getBoundingClientRect().toJSON() as DOMRect));
  expect((await said).top, "what is wrong is under all there is to change").toBeGreaterThanOrEqual((await last).bottom);

  await page.locator(".editor-card [role=tab]").nth(3).click();
  await settled(page);
  expect(await page.evaluate(unreached), "how it looks").toEqual([]);
  const under = await page.locator(".editor__main").evaluate((main) => {
    main.scrollTo(0, main.scrollHeight);
    const all = [...main.querySelectorAll(".editor-card *")].filter((one) => one.checkVisibility()).map((one) => one.getBoundingClientRect().bottom);
    return { scrolls: main.scrollTop > 0, room: main.getBoundingClientRect().bottom - Math.max(...all) };
  });
  expect(under.scrolls, "or this says nothing").toBe(true);
  expect(under.room).toBeGreaterThanOrEqual(8);
});

/** Letters as tall as those of Segoe UI, which are taller than their line. */
const TALL_LETTERS = `@font-face { font-family: Tall; src: local("Segoe UI"), local("Arial"), local("Liberation Sans"), local("DejaVu Sans"), local("Helvetica"); ascent-override: 107.9%; descent-override: 25.1%; line-gap-override: 0%; }`;

/** All there is to know of how `text` is drawn, to be read where it cannot be looked at: what it is in, its lines, its ink and its letters. */
async function drawingOf(page: Page, text: Locator): Promise<string> {
  const measured = await text.evaluate((element) => {
    const said = (box: DOMRect) => [box.left, box.top, box.right, box.bottom].map((side) => Math.round(side * 100) / 100);
    const { font, fontFamily, fontSize, fontWeight, fontStyle, lineHeight, textRendering, fontKerning } = getComputedStyle(element);
    const range = document.createRange();
    range.selectNodeContents(element);
    const pen = document.createElement("canvas").getContext("2d")!;
    const inkAt = (wanted: string) => {
      pen.font = wanted;
      const all = pen.measureText(element.textContent ?? "");
      return { taken: pen.font, ink: [all.actualBoundingBoxAscent, all.actualBoundingBoxDescent], box: [all.fontBoundingBoxAscent, all.fontBoundingBoxDescent], width: all.width };
    };
    return {
      element: said(element.getBoundingClientRect()),
      lines: [...range.getClientRects()].map(said),
      client: [element.clientWidth, element.clientHeight],
      scroll: [element.scrollWidth, element.scrollHeight],
      offset: [(element as HTMLElement).offsetWidth, (element as HTMLElement).offsetHeight],
      style: { font, fontFamily, fontSize, fontWeight, lineHeight, textRendering, fontKerning },
      its: inkAt(font),
      large: inkAt(`${fontStyle} ${fontWeight} 1000px ${fontFamily}`),
      loaded: [...document.fonts].map((one) => `${one.family} ${one.weight} ${one.status}`),
      pixels: devicePixelRatio,
    };
  });
  // The one the system gives for it, whatever it is called here.
  const devtools = await page.context().newCDPSession(page);
  await devtools.send("DOM.enable");
  await devtools.send("CSS.enable");
  await text.evaluate((element) => element.setAttribute("data-drawing", ""));
  const { root } = await devtools.send("DOM.getDocument");
  const { nodeId } = await devtools.send("DOM.querySelector", { nodeId: root.nodeId, selector: "[data-drawing]" });
  const { fonts } = await devtools.send("CSS.getPlatformFontsForNode", { nodeId });
  await text.evaluate((element) => element.removeAttribute("data-drawing"));
  return JSON.stringify({ ...measured, fonts, browser: page.context().browser()?.version() }, null, 1);
}

test("letters taller than their line are not taken for cut ones, and those that are cut are", async ({ page }) => {
  await giveWindow(page);
  await open(page);
  await page.addStyleTag({ content: `${TALL_LETTERS} .plinth-button__label { font-family: Tall !important; }` });
  const label = page.locator(".panel-miniature .plinth-button__label", { hasText: "Volume up" });
  await page.evaluate(() => document.fonts.load("20px Tall"));
  await settled(page);
  expect(await label.evaluate((one) => one.scrollHeight - one.clientHeight), "the box of the letters is over the line").toBeGreaterThan(1);
  expect(await page.evaluate(drawnWrong), await drawingOf(page, label)).toEqual([]);

  // A line that takes the foot of the p.
  await page.addStyleTag({ content: ".plinth-button__label { height: 1em !important; }" });
  await settled(page);
  const cut = await page.evaluate(drawnWrong);
  expect(cut.filter((one) => one.includes("Volume up") && one.includes("cuts what is in it down"))).toHaveLength(1);
});

test("a long macro scrolls by itself, and makes the window no taller", async ({ page }) => {
  const { problem: _, template, ...rest } = FULL_CARD.editor!;
  await giveWindow(page);
  await open(page, "en", { ...FULL_CARD, editor: { ...rest, template: { ...template!, buttons: template!.buttons.map((one) => ({ ...one, faces: [], labelLanguage: null, changesEveryLanguage: false })) } } });
  await settled(page);
  const { height } = await sizeOf(page);
  await goTo(page, 2);
  await page.locator('.editor-panel [data-button="map"]').click();
  await expect(page.locator(".step-row")).toHaveCount(16);
  await settled(page);
  const over = (selector: string) => page.locator(selector).evaluate((one) => one.scrollHeight - one.clientHeight);
  expect(await over(".step-list")).toBeGreaterThan(0);
  expect(await over(".editor__main")).toBeLessThanOrEqual(0);
  expect((await sizeOf(page)).height).toBe(height);
});

test("the tabs of a card do not go into the margin beside them: the window is made wider first", async ({ page }) => {
  await giveWindow(page);
  // In German the panel asks for less than the card has at most.
  await open(page, "de", { displays: THREE_DISPLAYS });
  await goTo(page, 2);
  await page.locator('.editor-panel [data-button="map"]').click();
  await settled(page);
  const { width } = await sizeOf(page);
  // Names a little longer than there are.
  await page.addStyleTag({ content: ".editor-gestures__one { letter-spacing: 3px; }" });
  await emitSettingsRoom(page);
  await settled(page);
  expect((await sizeOf(page)).width).toBeGreaterThan(width);
  expect(await page.locator(".editor-gestures").evaluate((tabs) => tabs.scrollWidth - tabs.clientWidth)).toBeLessThanOrEqual(0);
});
