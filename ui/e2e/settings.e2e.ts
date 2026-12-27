import { expect, type Locator, type Page, test } from "@playwright/test";

import defaultTheme from "../src/testing/fixtures/themes/default.json" with { type: "json" };
import {
  calls,
  contrastProblems,
  emitDisplaysChanged,
  emitPanelChanged,
  emitSettingsChanged,
  type FakeCall,
  type FakeOptions,
  installFakeBackend,
  THREE_DISPLAYS,
} from "./fakeBackend";

// The page of the settings window as it opens: `settings_window_spec` in crates/plinth-tauri/src/window.rs.
test.use({ viewport: { width: 880, height: 600 } });

test.beforeEach(async ({ page }) => {
  await installFakeBackend(page);
});

/** The arguments of the last `cmd` the UI sent. */
async function lastArgs(page: Page, cmd: string): Promise<FakeCall["args"]> {
  return (await calls(page)).filter((c) => c.cmd === cmd).at(-1)?.args;
}

/** The arguments of the last `set_display_settings` the UI sent. */
const lastSet = (page: Page) => lastArgs(page, "set_display_settings");

/** The two displays of the fake backend, by the name the map gives them. */
const MAIN = "DISPLAY1, 1920 × 1080, main display";
const SECOND = "DISPLAY2, 2560 × 1440";

/** What the user presses to pick `name`: the label of its choice. */
function choice(page: Page, name: string): Locator {
  return page.locator("label", { has: page.getByRole("radio", { name, exact: true }) });
}

/**
 * Opens Plinth settings on the backend of `options` and waits until it is
 * painted: every setting there, on the default theme, with its fonts.
 */
async function openSettings(page: Page, options: FakeOptions = {}): Promise<void> {
  await installFakeBackend(page, options);
  await page.goto("/#settings");
  for (const name of ["Where the panel goes", "Show as", "Sidebar side", "Layout", "Key size", "Animations"]) {
    await expect(page.getByRole("group", { name })).toBeVisible();
  }
  await expect(page.getByRole("region", { name: "Template check" })).toBeVisible();
  await expect(page.locator("main.settings-window")).toHaveCSS("background-color", "rgb(17, 18, 26)");
  await page.evaluate(async () => {
    await document.fonts.ready;
    await new Promise((done) => requestAnimationFrame(() => requestAnimationFrame(done)));
  });
}

/** How much taller and wider than its box the content of `selector` is: zeros when nothing overflows it. */
function overflowOf(page: Page, selector: string): Promise<{ down: number; across: number }> {
  return page.locator(selector).evaluate((element) => ({
    down: element.scrollHeight - element.clientHeight,
    across: element.scrollWidth - element.clientWidth,
  }));
}

/**
 * The texts of the window that are not whole: out of the window, or cut by
 * an element around them that hides or scrolls what does not fit. A text for
 * screen readers alone, in a box of a pixel, is not on screen to be cut.
 */
function cutTexts(page: Page): Promise<string[]> {
  return page.locator("main.settings-window").evaluate((main) => {
    const cut: string[] = [];
    const texts = document.createTreeWalker(main, NodeFilter.SHOW_TEXT);
    while (texts.nextNode()) {
      const text = texts.currentNode;
      if (text.textContent?.trim() === "") continue;
      const range = document.createRange();
      range.selectNodeContents(text);
      const box = range.getBoundingClientRect();
      const around: Element[] = [];
      for (let element = text.parentElement; element !== null; element = element.parentElement) around.push(element);
      const readOnly = around.some((element) => {
        const { width, height } = element.getBoundingClientRect();
        return width <= 1 && height <= 1;
      });
      if (readOnly) continue;
      const windowBox = new DOMRect(0, 0, window.innerWidth, window.innerHeight);
      const limits = around
        .filter((element) => getComputedStyle(element).overflow !== "visible")
        .map((element) => element.getBoundingClientRect());
      // Half a pixel of rounding across, and two down: the box of a text is taller than its letters.
      const whole = [windowBox, ...limits].every(
        (limit) =>
          box.left >= limit.left - 0.5 &&
          box.right <= limit.right + 0.5 &&
          box.top >= limit.top - 2 &&
          box.bottom <= limit.bottom + 2,
      );
      if (!whole) cut.push(text.textContent ?? "");
    }
    return cut;
  });
}

const NO_OVERFLOW = { down: 0, across: 0 };

/** What could scroll in the window: the page, the window, what holds the two columns and each of them. */
const SCROLLERS = [
  "html",
  "main.settings-window",
  ".settings-window__body",
  ".settings-window__map",
  ".settings-window__options",
];

test("the settings view draws the displays and saves a choice", async ({ page }) => {
  await page.goto("/#settings");
  const main = page.getByRole("radio", { name: MAIN });
  const display2 = page.getByRole("radio", { name: SECOND });
  const fullScreen = page.getByRole("radio", { name: "Full screen", exact: true });
  const asWindow = page.getByRole("radio", { name: "Window", exact: true });
  await expect(main).toBeChecked();
  await expect(asWindow).toBeChecked();
  await expect(page.getByText("Window on DISPLAY1", { exact: true })).toBeVisible();
  // The panel is not drawn in the settings window.
  await expect(page.getByRole("button")).toHaveCount(0);

  await choice(page, SECOND).click();
  await expect.poll(() => lastSet(page)).toEqual({ monitor: "\\\\.\\DISPLAY2", fullScreen: false });
  await expect(display2).toBeChecked();
  await choice(page, "Full screen").click();
  await expect.poll(() => lastSet(page)).toEqual({ monitor: "\\\\.\\DISPLAY2", fullScreen: true });
  await expect(page.getByText("Full screen on DISPLAY2", { exact: true })).toBeVisible();

  // Another display keeps the full screen.
  await choice(page, MAIN).click();
  await expect.poll(() => lastSet(page)).toEqual({ monitor: "\\\\.\\DISPLAY1", fullScreen: true });
  await expect(main).toBeChecked();
  await expect(fullScreen).toBeChecked();

  await choice(page, "Window").click();
  await expect.poll(() => lastSet(page)).toEqual({ monitor: null, fullScreen: false });
  await expect(asWindow).toBeChecked();
  await expect(main).toBeChecked();
});

test("a saved display that is not connected gives way to another one, as a window", async ({ page }) => {
  await openSettings(page, { saved: { monitor: "\\\\.\\DISPLAY6", fullScreen: true } });
  await expect(page.getByRole("radio", { name: "DISPLAY6 · not connected" })).toBeChecked();
  await expect(page.getByText("The panel is a window on the main display until it is back.")).toBeVisible();
  await expect(page.getByText("Window on DISPLAY1", { exact: true })).toBeVisible();
  expect(await cutTexts(page)).toEqual([]);

  await choice(page, SECOND).click();
  await expect.poll(() => lastSet(page)).toEqual({ monitor: "\\\\.\\DISPLAY2", fullScreen: false });
  await expect(page.getByText(/not connected/)).toHaveCount(0);
  await expect(page.getByText("Window on DISPLAY2", { exact: true })).toBeVisible();
});

const DESKS: { name: string; options: FakeOptions; displays: number }[] = [
  { name: "one display", options: { displays: THREE_DISPLAYS.slice(0, 1) }, displays: 1 },
  { name: "two displays", options: {}, displays: 2 },
  { name: "three displays", options: { displays: THREE_DISPLAYS }, displays: 3 },
];

for (const { name, options, displays } of DESKS) {
  test(`every setting is in view with ${name}`, async ({ page }) => {
    await openSettings(page, options);
    const map = page.getByRole("group", { name: "Where the panel goes" });
    await expect(map.getByRole("radio")).toHaveCount(displays);
    for (const selector of SCROLLERS) expect(await overflowOf(page, selector), selector).toEqual(NO_OVERFLOW);
    expect(await cutTexts(page)).toEqual([]);
    await expect(page.getByText("No contrast problems")).toBeInViewport({ ratio: 1 });
  });
}

test("the choices of each setting are in one row", async ({ page }) => {
  await openSettings(page);
  for (const [name, count] of [
    ["Show as", 2],
    ["Sidebar side", 2],
    ["Layout", 2],
    ["Key size", 3],
    ["Animations", 3],
  ] as const) {
    const labels = page.getByRole("group", { name }).locator("label");
    await expect(labels).toHaveCount(count);
    const boxes = await labels.evaluateAll((all) =>
      all.map((label) => {
        const { left, right, top } = label.getBoundingClientRect();
        return { left, right, top };
      }),
    );
    for (const [index, box] of boxes.entries()) {
      expect(box.top, `${name}, choice ${index + 1}`).toBeCloseTo(boxes[0].top, 0);
      if (index > 0) expect(box.left, `${name}, choice ${index + 1}`).toBeGreaterThanOrEqual(boxes[index - 1].right - 1);
    }
  }
});

const REFUSAL =
  "`full/` does not fit this key size: the theme does not fit the panel: page grid height needs 328px but only 300px are available";

test("with many contrast problems only the settings scroll, and a refusal is still in view", async ({ page }) => {
  await openSettings(page, { displays: THREE_DISPLAYS, contrast: contrastProblems(20), refuse: REFUSAL });
  const lines = page.getByRole("region", { name: "Template check" }).getByRole("listitem");
  await expect(lines).toHaveCount(20);
  const options = page.locator(".settings-window__options");
  const others = SCROLLERS.filter((selector) => selector !== ".settings-window__options");
  expect((await overflowOf(page, ".settings-window__options")).down).toBeGreaterThan(0);
  expect((await overflowOf(page, ".settings-window__options")).across).toBe(0);
  for (const selector of others) expect(await overflowOf(page, selector), selector).toEqual(NO_OVERFLOW);

  // The last problem is reached with the wheel, and the map does not move.
  const map = page.getByRole("group", { name: "Where the panel goes" });
  const before = await map.boundingBox();
  await options.hover();
  await page.mouse.wheel(0, 5000);
  await expect(lines.last()).toBeInViewport({ ratio: 1 });
  expect(await map.boundingBox()).toEqual(before);

  // A refused display is told at the foot, whatever is scrolled, and nothing changes.
  const alert = page.getByRole("alert");
  await choice(page, "DISPLAY2, 1920 × 480").click();
  await expect(alert).toHaveText(REFUSAL);
  await expect(alert).toBeInViewport({ ratio: 1 });
  await expect(page.getByRole("radio", { name: "DISPLAY1, 5120 × 1440, main display" })).toBeChecked();
  await expect(page.getByText("Window on DISPLAY1", { exact: true })).toBeVisible();

  // So is a refused key size, with its choices at the top of the column.
  await choice(page, "Large").click();
  await expect(alert).toBeInViewport({ ratio: 1 });
  await expect(page.getByRole("radio", { name: "Medium", exact: true })).toBeChecked();
  for (const selector of others) expect(await overflowOf(page, selector), selector).toEqual(NO_OVERFLOW);
});

/** Turns the wheel over `selector` until `target` is whole in the window; it fails if that never happens. */
async function wheelTo(page: Page, selector: string, target: Locator): Promise<void> {
  await page.locator(selector).hover({ position: { x: 5, y: 5 } });
  await page.mouse.wheel(0, 5000);
  await expect(target).toBeInViewport({ ratio: 1 });
}

test("in a small window the columns become one, and everything is reached", async ({ page }) => {
  await page.setViewportSize({ width: 600, height: 400 });
  await openSettings(page, { displays: THREE_DISPLAYS });
  const map = page.locator(".settings-window__map");
  const options = page.locator(".settings-window__options");
  const [above, below] = [(await map.boundingBox())!, (await options.boundingBox())!];
  expect(below.y).toBeGreaterThanOrEqual(above.y + above.height);
  // It scrolls whole, and only downwards.
  expect((await overflowOf(page, ".settings-window__body")).down).toBeGreaterThan(0);
  expect(await overflowOf(page, ".settings-window__options")).toEqual(NO_OVERFLOW);
  for (const selector of SCROLLERS) expect((await overflowOf(page, selector)).across, selector).toBe(0);

  await wheelTo(page, ".settings-window__body", page.getByText("No contrast problems"));
  // Every choice can be brought into the window whole.
  const labels = page.locator("main.settings-window label");
  const count = await labels.count();
  // Three displays, twelve choices and the mouse.
  expect(count).toBe(16);
  for (let index = 0; index < count; index += 1) {
    await labels.nth(index).scrollIntoViewIfNeeded();
    await expect(labels.nth(index)).toBeInViewport({ ratio: 1 });
  }
});

test("the columns become one under 760 pixels of width", async ({ page }) => {
  await openSettings(page);
  const isBeside = async () => {
    const map = (await page.locator(".settings-window__map").boundingBox())!;
    const options = (await page.locator(".settings-window__options").boundingBox())!;
    return options.x >= map.x + map.width;
  };
  await page.setViewportSize({ width: 760, height: 600 });
  await expect.poll(isBeside).toBe(true);
  await page.setViewportSize({ width: 759, height: 600 });
  await expect.poll(isBeside).toBe(false);
});

test("in a low window both columns are reached", async ({ page }) => {
  // A display lower than the settings: the window is cut to its work area.
  await page.setViewportSize({ width: 880, height: 360 });
  await openSettings(page, { displays: THREE_DISPLAYS });
  await wheelTo(page, ".settings-window__map", page.getByText("Window on DISPLAY1", { exact: true }));
  await wheelTo(page, ".settings-window__options", page.getByText("No contrast problems"));
});

test("every setting is reached and changed with the keyboard", async ({ page }) => {
  await openSettings(page);
  const group = (name: string) => page.getByRole("group", { name });
  const steps: { stop: Locator; key: string; cmd: string; args: unknown }[] = [
    {
      stop: group("Where the panel goes"),
      key: "ArrowRight",
      cmd: "set_display_settings",
      args: { monitor: "\\\\.\\DISPLAY2", fullScreen: false },
    },
    {
      stop: group("Show as"),
      key: "ArrowLeft",
      cmd: "set_display_settings",
      args: { monitor: "\\\\.\\DISPLAY2", fullScreen: true },
    },
    { stop: group("Sidebar side"), key: "ArrowLeft", cmd: "set_sidebar_side", args: { side: "left" } },
    {
      stop: page.locator("label", { has: page.getByRole("checkbox", { name: "Keep the mouse off the panel" }) }),
      key: "Space",
      cmd: "set_keep_mouse_off",
      args: { on: false },
    },
    { stop: group("Layout"), key: "ArrowRight", cmd: "set_layout", args: { layout: "fixed" } },
    { stop: group("Key size"), key: "ArrowRight", cmd: "set_key_size", args: { keySize: "large" } },
    { stop: group("Animations"), key: "ArrowRight", cmd: "set_motion", args: { motion: "system" } },
  ];
  // One stop of the Tab key for each setting, in the order they are read.
  for (const { stop, key, cmd, args } of steps) {
    await page.keyboard.press("Tab");
    await expect(stop.locator("input:focus")).toHaveCount(1);
    await page.keyboard.press(key);
    await expect.poll(() => lastArgs(page, cmd)).toEqual(args);
    // The change is shown, with the focus still there to go on.
    await expect(stop.locator("input:focus")).toBeChecked({ checked: key !== "Space" });
  }
});

test("the settings view changes the key size", async ({ page }) => {
  await page.goto("/#settings");
  const small = page.getByRole("radio", { name: "Small", exact: true });
  const medium = page.getByRole("radio", { name: "Medium", exact: true });
  await expect(page.getByRole("group", { name: "Key size" })).toBeVisible();
  await expect(medium).toBeChecked();
  await expect(small).not.toBeChecked();

  await small.click();
  await expect
    .poll(async () => (await calls(page)).filter((c) => c.cmd === "set_key_size").at(-1)?.args)
    .toEqual({ keySize: "small" });
  await expect(small).toBeChecked();
  await expect(medium).not.toBeChecked();
  await expect(page.getByRole("alert")).toHaveCount(0);
});

test("the settings view says the grid that fits with each key size", async ({ page }) => {
  await page.goto("/#settings");
  const keySize = page.getByRole("group", { name: "Key size" });
  await expect(page.getByRole("radio", { name: "Medium", exact: true })).toBeChecked();
  await expect(keySize.getByText("Your panel fits up to 3 rows × 8 keys")).toBeVisible();

  await page.getByRole("radio", { name: "Large", exact: true }).click();
  await expect(keySize.getByText("Your panel fits up to 2 rows × 7 keys")).toBeVisible();
  await expect(page.getByText("Your panel fits up to 3 rows × 8 keys")).toHaveCount(0);

  await page.getByRole("radio", { name: "Small", exact: true }).click();
  await expect(keySize.getByText("Your panel fits up to 4 rows × 10 keys")).toBeVisible();
  await expect(page.getByText("Your panel fits up to 2 rows × 7 keys")).toHaveCount(0);
});

test("the settings view changes the layout", async ({ page }) => {
  await page.goto("/#settings");
  const fill = page.getByRole("radio", { name: "Fill screen" });
  const fixed = page.getByRole("radio", { name: "Fixed keys" });
  await expect(page.getByRole("group", { name: "Layout" })).toBeVisible();
  await expect(fill).toBeChecked();
  await expect(fixed).not.toBeChecked();

  await fixed.click();
  await expect
    .poll(async () => (await calls(page)).filter((c) => c.cmd === "set_layout").at(-1)?.args)
    .toEqual({ layout: "fixed" });
  await expect(fixed).toBeChecked();
  await expect(fill).not.toBeChecked();
  await expect(page.getByText("The size of every key")).toBeVisible();
  await expect(page.getByRole("alert")).toHaveCount(0);
});

test("settings saves the animations choice", async ({ page }) => {
  await page.goto("/#settings");
  const always = page.getByRole("radio", { name: "Always animate" });
  const reduce = page.getByRole("radio", { name: "Reduce motion" });
  await expect(page.getByRole("group", { name: "Animations" })).toBeVisible();
  await expect(always).toBeChecked();
  await expect(reduce).not.toBeChecked();
  await expect(page.getByText("Slides and zooms even when Windows asks for less motion")).toBeVisible();

  await reduce.click();
  await expect
    .poll(async () => (await calls(page)).filter((c) => c.cmd === "set_motion").at(-1)?.args)
    .toEqual({ motion: "reduced" });
  await expect(reduce).toBeChecked();
  await expect(always).not.toBeChecked();
  await expect(page.getByText("Fades instead of sliding or zooming")).toBeVisible();
  await expect(page.getByText("Slides and zooms even when Windows asks for less motion")).toHaveCount(0);
  await expect(page.getByRole("alert")).toHaveCount(0);
});

test("settings keeps the mouse off the panel until it is unchecked", async ({ page }) => {
  await page.goto("/#settings");
  const box = page.getByRole("checkbox", { name: "Keep the mouse off the panel" });
  await expect(box).toBeChecked();
  await expect(page.getByText("Only while the panel is full screen, on a display that is not the main one")).toBeVisible();

  await box.uncheck();
  await expect
    .poll(async () => (await calls(page)).filter((c) => c.cmd === "set_keep_mouse_off").at(-1)?.args)
    .toEqual({ on: false });
  await expect(box).not.toBeChecked();
});

test("settings puts the sidebar on the side chosen", async ({ page }) => {
  await page.goto("/#settings");
  const left = page.getByRole("radio", { name: "Left", exact: true });
  const right = page.getByRole("radio", { name: "Right", exact: true });
  await expect(page.getByRole("group", { name: "Sidebar side" })).toBeVisible();
  await expect(right).toBeChecked();

  await left.click();
  await expect
    .poll(async () => (await calls(page)).filter((c) => c.cmd === "set_sidebar_side").at(-1)?.args)
    .toEqual({ side: "left" });
  await expect(left).toBeChecked();
  await expect(right).not.toBeChecked();
});

test("settings follows the mouse button of the panel without a reload", async ({ page }) => {
  await page.goto("/#settings");
  const box = page.getByRole("checkbox", { name: "Keep the mouse off the panel" });
  await expect(box).toBeChecked();
  // The view listens before the panel says anything.
  await expect
    .poll(async () => (await calls(page)).filter((c) => c.cmd === "plugin:event|listen").length)
    .toBeGreaterThanOrEqual(2);
  const loads = await page.evaluate(() => performance.getEntriesByType("navigation").length);

  await emitSettingsChanged(page, { keepMouseOff: false });

  await expect(box).not.toBeChecked();
  expect(await page.evaluate(() => performance.getEntriesByType("navigation").length)).toBe(loads);
});

/** Opens Plinth settings as `openSettings` does, already listening to what Rust announces. */
async function openListening(page: Page, options: FakeOptions): Promise<void> {
  await openSettings(page, options);
  await expect
    .poll(async () =>
      (await calls(page)).some(
        ({ cmd, args }) =>
          cmd === "plugin:event|listen" && (args as { event: string }).event === "settings-changed",
      ),
    )
    .toBe(true);
}

/** The names of the displays drawn in the map, in the order of the list. */
const drawnDisplays = (page: Page) => page.locator(".display-map__display .display-map__name");

const [WIDE, ABOVE, TOUCH] = THREE_DISPLAYS;
const TOUCH_NAME = "DISPLAY2, 1920 × 480";

test("a display connected or removed with the settings open is drawn or goes away", async ({ page }) => {
  await openListening(page, { displays: [WIDE, TOUCH] });
  await expect(drawnDisplays(page)).toHaveText(["DISPLAY1 · main", "DISPLAY2"]);

  await emitDisplaysChanged(page, THREE_DISPLAYS);
  await expect(drawnDisplays(page)).toHaveText(["DISPLAY1 · main", "DISPLAY6", "DISPLAY2"]);
  // Where it is: over the main display.
  const box = async (name: string) => (await choice(page, name).boundingBox())!;
  const above = await box("DISPLAY6, 1920 × 1080");
  const wide = await box("DISPLAY1, 5120 × 1440, main display");
  expect(above.y + above.height).toBeLessThanOrEqual(wide.y);
  expect(await cutTexts(page)).toEqual([]);

  await emitDisplaysChanged(page, [WIDE, ABOVE]);
  await expect(drawnDisplays(page)).toHaveText(["DISPLAY1 · main", "DISPLAY6"]);
  // It was not the chosen one: nothing is missed.
  await expect(page.getByText(/not connected/)).toHaveCount(0);
  await expect(page.getByText("Window on DISPLAY1", { exact: true })).toBeVisible();
  expect(await lastSet(page)).toBeUndefined();
});

test("a display that changes its resolution is drawn with the new one", async ({ page }) => {
  await openListening(page, {});
  const second = choice(page, SECOND);
  const before = (await second.boundingBox())!;
  expect(before.width).toBeGreaterThan(before.height);

  // Turned on its side.
  await emitDisplaysChanged(page, [
    { ...WIDE, width: 1920, height: 1080 },
    { id: "\\\\.\\DISPLAY2", name: "DISPLAY2", x: 1920, y: 0, width: 1440, height: 2560, primary: false },
  ]);

  const turned = choice(page, "DISPLAY2, 1440 × 2560");
  await expect(turned.getByText("1440 × 2560", { exact: true })).toBeVisible();
  await expect(second).toHaveCount(0);
  const after = (await turned.boundingBox())!;
  expect(after.height).toBeGreaterThan(after.width);
});

test("the chosen display is missed while it is away, and comes back as it was", async ({ page }) => {
  await openListening(page, { displays: THREE_DISPLAYS, saved: { monitor: TOUCH.id, fullScreen: true } });
  const missing = page.getByRole("radio", { name: "DISPLAY2 · not connected" });
  const meanwhile = page.getByText("The panel is a window on the main display until it is back.");
  await expect(page.getByRole("radio", { name: TOUCH_NAME })).toBeChecked();
  await expect(page.getByText("Full screen on DISPLAY2", { exact: true })).toBeVisible();
  await expect(missing).toHaveCount(0);

  await emitDisplaysChanged(page, [WIDE, ABOVE]);
  await expect(missing).toBeChecked();
  await expect(meanwhile).toBeVisible();
  // It is told under the map, and not drawn in it.
  await expect(drawnDisplays(page)).toHaveText(["DISPLAY1 · main", "DISPLAY6"]);
  const map = (await page.locator(".display-map").boundingBox())!;
  expect((await meanwhile.boundingBox())!.y).toBeGreaterThanOrEqual(map.y + map.height);
  await expect(page.getByText("Window on DISPLAY1", { exact: true })).toBeVisible();
  expect(await cutTexts(page)).toEqual([]);

  await emitDisplaysChanged(page, THREE_DISPLAYS);
  await expect(page.getByRole("radio", { name: TOUCH_NAME })).toBeChecked();
  await expect(page.getByRole("radio", { name: "Full screen", exact: true })).toBeChecked();
  await expect(page.getByText("Full screen on DISPLAY2", { exact: true })).toBeVisible();
  await expect(meanwhile).toHaveCount(0);
  // The choice was kept all along: the window saved nothing.
  expect(await lastSet(page)).toBeUndefined();
});

test("another display picked while the chosen one is away gets the panel as a window", async ({ page }) => {
  await openListening(page, { displays: THREE_DISPLAYS, saved: { monitor: TOUCH.id, fullScreen: true } });
  await emitDisplaysChanged(page, [WIDE, ABOVE]);
  await expect(page.getByRole("radio", { name: "DISPLAY2 · not connected" })).toBeChecked();

  await choice(page, "DISPLAY6, 1920 × 1080").click();

  await expect.poll(() => lastSet(page)).toEqual({ monitor: ABOVE.id, fullScreen: false });
  await expect(page.getByText("Window on DISPLAY6", { exact: true })).toBeVisible();
  await expect(page.getByRole("radio", { name: "Window", exact: true })).toBeChecked();
  await expect(page.getByText(/not connected/)).toHaveCount(0);
});

test("a chosen display that no template fits any more is told", async ({ page }) => {
  await openListening(page, { displays: THREE_DISPLAYS, saved: { monitor: TOUCH.id, fullScreen: true } });
  await expect(page.getByText("Full screen on DISPLAY2", { exact: true })).toBeVisible();

  const low = { ...TOUCH, width: 640, height: 160 };
  await emitDisplaysChanged(page, [WIDE, ABOVE, low], { monitor: WIDE.id, fullScreen: false });

  await expect(
    page.getByText("No template fits DISPLAY2. The panel is a window on the main display."),
  ).toBeVisible();
  await expect(page.getByText("Window on DISPLAY1", { exact: true })).toBeVisible();
  await expect(page.getByRole("radio", { name: "DISPLAY2, 640 × 160" })).toBeChecked();
});

test("settings uses the default theme whatever the template", async ({ page }) => {
  const magenta = "#ff00ff";
  await installFakeBackend(page, { theme: { ...defaultTheme.vars, "--plinth-color-panel-background": magenta } });
  /** The panel background a window's frame has: the variable it is given, and the colour drawn. */
  const background = (selector: string) =>
    page.locator(selector).evaluate((frame) => ({
      variable: frame.style.getPropertyValue("--plinth-color-panel-background"),
      drawn: getComputedStyle(frame).backgroundColor,
    }));

  // The panel is drawn with the template's theme.
  await page.goto("/");
  await expect(page.getByRole("button", { name: "Lock" })).toBeVisible();
  expect(await background(".panel")).toEqual({ variable: magenta, drawn: "rgb(255, 0, 255)" });

  // The settings and import windows are drawn with `default`.
  const fromDefault = { variable: defaultTheme.vars["--plinth-color-panel-background"], drawn: "rgb(17, 18, 26)" };
  // Each window loads the page anew on its hash.
  await page.goto("/#settings");
  await page.reload();
  await expect(page.getByRole("group", { name: "Where the panel goes" })).toBeVisible();
  await expect.poll(() => background("main.settings-window")).toEqual(fromDefault);
  await page.goto("/#import");
  await page.reload();
  await expect(page.getByRole("heading", { name: "Import Stream Deck profile" })).toBeVisible();
  await expect.poll(() => background("main.settings")).toEqual(fromDefault);
});

test("settings lists the template's contrast problems", async ({ page }) => {
  await installFakeBackend(page, {
    contrast: [
      {
        component: "danger_key",
        tone: "danger",
        foreground: "color.button.text.rest",
        background: "color.button.background.rest",
        ratio: 2.08,
        required: 4.5,
      },
      {
        component: null,
        tone: null,
        foreground: "color.button.border",
        background: "color.sidebar.background",
        ratio: 1.5,
        required: 3,
      },
    ],
  });
  await page.goto("/#settings");
  const check = page.getByRole("region", { name: "Template check" });
  await expect(check.getByRole("listitem")).toHaveText([
    "danger_key · color.button.text.rest on color.button.background.rest · 2.1:1 (needs 4.5:1)",
    "theme · color.button.border on color.sidebar.background · 1.5:1 (needs 3:1)",
  ]);
  // A warning, not a refusal: nothing is shown as an error.
  await expect(page.getByRole("alert")).toHaveCount(0);

  // Another template picked in the tray is checked again.
  await emitPanelChanged(page);
  await expect(check.getByText("No contrast problems")).toBeVisible();
  await expect(check.getByRole("listitem")).toHaveCount(0);
});
