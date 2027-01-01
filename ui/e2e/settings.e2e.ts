import { type BrowserContext, expect, type Locator, type Page, test } from "@playwright/test";

import svgStills from "../src/testing/fixtures/svg-stills.json" with { type: "json" };
import type { KeySize, OpenApplication, WidgetCheck } from "../src/adapters/panelApi";
import defaultTheme from "../src/testing/fixtures/themes/default.json" with { type: "json" };
import { asRead } from "../src/testing/saying";
import { CATALOGUES } from "../src/texts";
import { sameAsEnglish } from "../src/texts/cases";
import type { UiLanguage } from "../src/texts/languages";
import {
  app,
  calls,
  changeApplications,
  changeTemplates,
  contrastProblems,
  DEFAULT_TEMPLATES,
  emitAnswered,
  emitDisplaysChanged,
  emitInUse,
  emitLanguageChanged,
  emitLocked,
  emitPanelChanged,
  emitReadings,
  emitSettingsChanged,
  emitTemplatePicked,
  type FakeApplication,
  type FakeApplications,
  type FakeCall,
  type FakeOptions,
  type FakeTemplate,
  game,
  heldAnswers,
  holdAnswers,
  installFakeBackend,
  letAnswerGo,
  readout,
  TEN_LANGUAGES,
  THREE_DISPLAYS,
  WIDGET_CHECKS,
} from "./fakeBackend";
import { expectFits, giveWindow, leaveSection, resizeByHand, settled, type Size, sizeOf, sizesAsked, SMALL, unreached, widenLetters } from "./windowSize";

// The page of the settings window as it opens: `settings_window_spec` in crates/plinth-tauri/src/window.rs. It only grows with
// `giveWindow`.
test.use({ viewport: { width: 1040, height: 660 } });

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

/** What the settings say under `Key size` with `Fill screen`. */
const ONLY_FOR_FIXED_KEYS = "Only for Fixed keys: Fill screen sizes keys itself";

/** How the panel moves: a list, since its choices are too long for a row. */
const animations = (page: Page): Locator => page.getByRole("combobox", { name: "Animations", exact: true });

/** How much the pictures of the template move: another list, under that one. */
const movingPictures = (page: Page): Locator => page.getByRole("combobox", { name: "Moving pictures", exact: true });

/**
 * `control` is explained by `text` in a line under the name of its setting, for everybody. For a time some were only for a
 * screen reader, when the window was taken for one that could not grow.
 */
async function expectExplained(control: Locator, text: string): Promise<void> {
  await expect(control).toHaveAccessibleDescription(text);
  const hint = control.page().getByText(text, { exact: true });
  await expect(hint).toBeVisible();
  const { drawn, under } = await hint.evaluate((element) => {
    const name = element.closest(".settings-window__setting")!.querySelector(".settings-window__label")!.getBoundingClientRect();
    const { left, top, width, height } = element.getBoundingClientRect();
    return { drawn: width > 20 && height >= 16, under: top >= name.bottom - 1 && Math.abs(left - name.left) < 1 };
  });
  expect({ drawn, under }, text).toEqual({ drawn: true, under: true });
}

/** The templates to choose from, over the settings. */
const picker = (page: Page): Locator => page.getByRole("combobox", { name: "Template", exact: true });

/** What the picker shows: the text of its chosen option. */
const shownTemplate = (page: Page): Promise<string | undefined> =>
  picker(page).evaluate((select: HTMLSelectElement) => select.selectedOptions[0]?.text);

/** The menu of the window, with its sections. */
const menu = (page: Page): Locator => page.getByRole("navigation", { name: "Sections", exact: true });

/** The entry `name` of the menu. */
const section = (page: Page, name: "Panel" | "Templates" | "Buttons" | "Applications" | "Plugins"): Locator =>
  menu(page).getByRole("button", { name, exact: true });

/**
 * Opens Plinth settings on the backend of `options` and waits until it is
 * painted: the templates, the menu, with the applications if Plinth has them, and every setting there, on the
 * default theme, with its fonts.
 */
async function openSettings(page: Page, options: FakeOptions = {}): Promise<void> {
  await installFakeBackend(page, options);
  await page.goto("/#settings");
  await expect(picker(page)).toBeVisible();
  for (const name of ["Where the panel goes", "Show as", "Sidebar side", "Layout", "Key size"]) {
    await expect(page.getByRole("group", { name })).toBeVisible();
  }
  await expect(animations(page)).toBeVisible();
  await expect(page.getByRole("region", { name: "Template check" })).toBeVisible();
  // It comes with its own answer, and moves what is beside it.
  if (options.applications?.supported !== false) await expect(section(page, "Applications")).toBeVisible();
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
 * screen readers alone, in a box of a pixel, is not on screen to be cut, and
 * those of the small panel are not there to be read.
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
      if (readOnly || around.some((element) => element.matches(".panel-miniature"))) continue;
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

/** The panel drawn small under the map. */
const miniature = (page: Page): Locator => page.locator(".settings-window__map .panel-miniature .panel");

const NO_OVERFLOW = { down: 0, across: 0 };

/** What could scroll in the window: the page, the window, its head, what holds the two columns and each of them. */
const SCROLLERS = [
  "html",
  "main.settings-window",
  ".settings-window__head",
  ".settings-window__body",
  ".settings-window__map",
  ".settings-window__options",
];

/** With the size its window has by now, all is in view: nothing scrolls. */
async function expectNothingOverflows(page: Page): Promise<void> {
  await settled(page);
  for (const selector of SCROLLERS) expect(await overflowOf(page, selector), selector).toEqual(NO_OVERFLOW);
}

test("the settings view draws the displays and saves a choice", async ({ page }) => {
  await page.goto("/#settings");
  const main = page.getByRole("radio", { name: MAIN });
  const display2 = page.getByRole("radio", { name: SECOND });
  const fullScreen = page.getByRole("radio", { name: "Full screen", exact: true });
  const asWindow = page.getByRole("radio", { name: "Window", exact: true });
  await expect(main).toBeChecked();
  await expect(asWindow).toBeChecked();
  await expect(page.getByText("Window on DISPLAY1", { exact: true })).toBeVisible();
  // The panel is only a picture in the settings window: none of its keys is a button there, only
  // the entries of the menu.
  await expect(miniature(page)).toBeVisible();
  // The templates have their section between the panel and the buttons now.
  await expect(page.getByRole("button")).toHaveText(["Panel", "Templates", "Buttons", "Applications", "Plugins"]);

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
    await giveWindow(page);
    await openSettings(page, options);
    const map = page.getByRole("group", { name: "Where the panel goes" });
    await expect(map.getByRole("radio")).toHaveCount(displays);
    await expectNothingOverflows(page);
    expect(await cutTexts(page)).toEqual([]);
    await expect(page.getByText("No contrast problems")).toBeInViewport({ ratio: 1 });
  });
}

test("on a display of 1024 pixels of width the menu gives way, and every setting is still reached", async ({ page }) => {
  // What is left of 1024 without the frame of the window.
  await giveWindow(page, { opened: SMALL, room: SMALL });
  await openSettings(page, { displays: THREE_DISPLAYS });
  await settled(page);
  expect(await page.evaluate(unreached)).toEqual([]);
  for (const selector of SCROLLERS) expect((await overflowOf(page, selector)).across, selector).toBe(0);
  const menu = page.getByRole("navigation", { name: "Sections", exact: true });
  const { width } = (await menu.boundingBox())!;
  expect(width).toBeLessThan(160);
  for (const name of ["Panel", "Templates", "Buttons", "Applications", "Plugins"]) {
    const entry = menu.getByRole("button", { name, exact: true });
    expect(await entry.evaluate((button) => button.scrollWidth - button.clientWidth), name).toBe(0);
  }
});

test("the choices of each setting are in one row", async ({ page }) => {
  await openSettings(page);
  for (const [name, count] of [
    ["Show as", 2],
    ["Sidebar side", 2],
    ["Layout", 2],
    ["Key size", 3],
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
  // The animations, which were three buttons, are a list: its choices, beside its name, and what the chosen one does under it.
  await expect(animations(page).locator("option")).toHaveText(["Always animate", "Follow Windows", "Reduce motion"]);
  const list = (await animations(page).boundingBox())!;
  const name = (await page.locator(".settings-window__listed").getByText("Animations", { exact: true }).boundingBox())!;
  expect(name.x + name.width).toBeLessThanOrEqual(list.x);
  await expectExplained(animations(page), "Slides and zooms even when Windows asks for less motion");
});

const REFUSAL =
  "`full/` does not fit this display: its buttons need 800 pixels of width, and there are 772 next to the sidebar";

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
  await expect(alert).toHaveText(asRead(REFUSAL));
  await expect(alert).toBeInViewport({ ratio: 1 });
  await expect(page.getByRole("radio", { name: "DISPLAY1, 5120 × 1440, main display" })).toBeChecked();
  await expect(page.getByText("Window on DISPLAY1", { exact: true })).toBeVisible();

  // So is a refused full screen, with its choices at the top of the column. The choice kept clears
  // the one before.
  await choice(page, "Window").click();
  await expect(alert).toHaveCount(0);
  await choice(page, "Full screen").click();
  await expect(alert).toHaveText(asRead(REFUSAL));
  await expect(alert).toBeInViewport({ ratio: 1 });
  await expect(page.getByRole("radio", { name: "Window", exact: true })).toBeChecked();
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
  await expect(picker(page)).toBeInViewport({ ratio: 1 });
  const labels = page.locator(".settings-window__body label");
  const count = await labels.count();
  // Three displays, nine choices, the mouse, the windows and the panel itself, which came later, and the names of
  // the animations and of the moving pictures, whose three choices are a list.
  expect(count).toBe(17);
  for (let index = 0; index < count; index += 1) {
    await labels.nth(index).scrollIntoViewIfNeeded();
    await expect(labels.nth(index)).toBeInViewport({ ratio: 1 });
  }
  for (const list of [animations(page), movingPictures(page)]) {
    await list.scrollIntoViewIfNeeded();
    await expect(list).toBeInViewport({ ratio: 1 });
  }
});

test("the columns become one under 760 pixels of width", async ({ page }) => {
  await openSettings(page);
  const isBeside = async () => {
    const map = (await page.locator(".settings-window__map").boundingBox())!;
    const options = (await page.locator(".settings-window__options").boundingBox())!;
    return options.x >= map.x + map.width;
  };
  await page.setViewportSize({ width: 760, height: 660 });
  await expect.poll(isBeside).toBe(true);
  await page.setViewportSize({ width: 759, height: 660 });
  await expect.poll(isBeside).toBe(false);
});

/** The box of `selector`, whole. */
const boxOf = async (page: Page, selector: string) => (await page.locator(selector).boundingBox())!;

test("the menu is at the left, and the columns are as wide as without it", async ({ page }) => {
  await openSettings(page);
  const entries = (await menu(page).boundingBox())!;
  expect([entries.x, entries.width]).toEqual([0, 160]);
  // The window less the menu is the 880 pixels the columns had: 428, and the rest.
  const [map, options] = [await boxOf(page, ".settings-window__map"), await boxOf(page, ".settings-window__options")];
  expect([map.x, map.width]).toEqual([160, 428]);
  expect([options.x, options.width]).toEqual([588, 452]);
});

test("under 920 pixels of width the menu is a row under the templates", async ({ page }) => {
  await openSettings(page);
  /** Whether the menu is beside the map, or over it, and the two columns side by side. */
  const layout = async () => {
    const entries = (await menu(page).boundingBox())!;
    const [map, options] = [await boxOf(page, ".settings-window__map"), await boxOf(page, ".settings-window__options")];
    return {
      menu: map.x >= entries.x + entries.width ? "beside" : map.y >= entries.y + entries.height ? "over" : "mixed",
      columns: options.x >= map.x + map.width ? 2 : 1,
    };
  };
  await page.setViewportSize({ width: 920, height: 660 });
  await expect.poll(layout).toEqual({ menu: "beside", columns: 2 });
  await page.setViewportSize({ width: 919, height: 660 });
  await expect.poll(layout).toEqual({ menu: "over", columns: 2 });

  const template = (await picker(page).boundingBox())!;
  const [first, second] = [(await section(page, "Panel").boundingBox())!, (await section(page, "Applications").boundingBox())!];
  expect(first.y).toBeGreaterThanOrEqual(template.y + template.height);
  expect(second.y).toBeCloseTo(first.y, 0);
  expect(second.x).toBeGreaterThanOrEqual(first.x + first.width);
});

test("in a low window both columns are reached", async ({ page }) => {
  // A display lower than the settings: the window is cut to its work area.
  await page.setViewportSize({ width: 1040, height: 360 });
  await openSettings(page, { displays: THREE_DISPLAYS });
  await wheelTo(page, ".settings-window__map", page.getByText("Window on DISPLAY1", { exact: true }));
  await expect(page.locator(".panel-miniature")).toBeInViewport({ ratio: 1 });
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
      stop: page.locator("label", { has: page.getByRole("checkbox", { name: "Show the panel on this PC" }) }),
      key: "Space",
      cmd: "set_panel_on_screen",
      args: { on: false },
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
    {
      stop: page.locator("label", { has: page.getByRole("checkbox", { name: "Keep windows off the panel" }) }),
      key: "Space",
      cmd: "set_keep_windows_off",
      args: { on: false },
    },
    { stop: group("Layout"), key: "ArrowRight", cmd: "set_layout", args: { layout: "fixed" } },
    { stop: group("Key size"), key: "ArrowRight", cmd: "set_key_size", args: { keySize: "large" } },
  ];
  // The template is over the settings, so it comes first.
  await page.keyboard.press("Tab");
  await expect(picker(page)).toBeFocused();
  // Then the menu, which says whose settings they are.
  for (const name of ["Panel", "Templates", "Buttons", "Applications", "Plugins"] as const) {
    await page.keyboard.press("Tab");
    await expect(section(page, name)).toBeFocused();
  }
  // One stop of the Tab key for each setting, in the order they are read.
  for (const { stop, key, cmd, args } of steps) {
    await page.keyboard.press("Tab");
    await expect(stop.locator("input:focus")).toHaveCount(1);
    await page.keyboard.press(key);
    await expect.poll(() => lastArgs(page, cmd)).toEqual(args);
    // The change is shown, with the focus still there to go on.
    await expect(stop.locator("input:focus")).toBeChecked({ checked: key !== "Space" });
  }
  // The last one is a list. Its letters pick in it on every system; the arrows open it on some.
  await page.keyboard.press("Tab");
  await expect(animations(page)).toBeFocused();
  await page.keyboard.press("f");
  await expect.poll(() => lastArgs(page, "set_motion")).toEqual({ motion: "system" });
  await expect(animations(page)).toHaveValue("system");
  await expect(animations(page)).toBeFocused();
  // Then another one.
  await page.keyboard.press("Tab");
  await expect(movingPictures(page)).toBeFocused();
  await page.keyboard.press("b");
  await expect.poll(() => lastArgs(page, "set_moving_pictures")).toEqual({ movingPictures: "balanced" });
  await expect(movingPictures(page)).toHaveValue("balanced");
  await expect(movingPictures(page)).toBeFocused();
});

test("the settings view changes the key size", async ({ page }) => {
  await page.goto("/#settings");
  const small = page.getByRole("radio", { name: "Small", exact: true });
  const medium = page.getByRole("radio", { name: "Medium", exact: true });
  await expect(page.getByRole("group", { name: "Key size" })).toBeVisible();
  // The key size only counts with `Fixed keys`.
  await expect(small).toBeDisabled();
  await choice(page, "Fixed keys").click();
  await expect(small).toBeEnabled();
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
  // With `Fill screen`, the smallest keys are the ones that count.
  await expect(keySize.getByText("Your panel fits up to 4 rows × 10 keys")).toBeVisible();
  await choice(page, "Fixed keys").click();
  await expect(keySize.getByText("Your panel fits up to 3 rows × 8 keys")).toBeVisible();
  await expect(page.getByText("Your panel fits up to 4 rows × 10 keys")).toHaveCount(0);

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
  await expect(page.getByText(ONLY_FOR_FIXED_KEYS, { exact: true })).toBeVisible();

  await fixed.click();
  await expect
    .poll(async () => (await calls(page)).filter((c) => c.cmd === "set_layout").at(-1)?.args)
    .toEqual({ layout: "fixed" });
  await expect(fixed).toBeChecked();
  await expect(fill).not.toBeChecked();
  await expect(page.getByText("The size of every key")).toBeVisible();
  await expect(page.getByText(ONLY_FOR_FIXED_KEYS)).toHaveCount(0);
  await expect(page.getByRole("alert")).toHaveCount(0);
});

test("settings saves the animations choice", async ({ page }) => {
  await page.goto("/#settings");
  const list = animations(page);
  await expect(list).toBeVisible();
  await expect(list.locator("option:checked")).toHaveText(["Always animate"]);
  await expectExplained(list, "Slides and zooms even when Windows asks for less motion");

  await list.selectOption({ label: "Reduce motion" });
  await expect
    .poll(async () => (await calls(page)).filter((c) => c.cmd === "set_motion").at(-1)?.args)
    .toEqual({ motion: "reduced" });
  await expect(list.locator("option:checked")).toHaveText(["Reduce motion"]);
  await expectExplained(list, "Fades instead of sliding or zooming");
  await expect(page.getByText("Slides and zooms even when Windows asks for less motion")).toHaveCount(0);
  await expect(page.getByRole("alert")).toHaveCount(0);
});

test("settings saves how much the pictures move, and keeps it", async ({ page }) => {
  await openSettings(page, { motion: "system" });
  const list = movingPictures(page);
  await expect(list.locator("option")).toHaveText(["Quality", "Balanced", "Performance"]);
  await expect(list.locator("option:checked")).toHaveText(["Quality"]);

  for (const [name, value] of [["Balanced", "balanced"], ["Performance", "performance"], ["Quality", "quality"]]) {
    await list.selectOption({ label: name });
    // As the window sends it, which is what Rust reads.
    await expect.poll(() => lastArgs(page, "set_moving_pictures")).toEqual({ movingPictures: value });
    await expect(list.locator("option:checked")).toHaveText([name]);
    await expect(page.getByRole("alert")).toHaveCount(0);
  }
  // How the pages move is another choice.
  await expect(animations(page)).toHaveValue("system");
  expect((await calls(page)).filter(({ cmd }) => cmd === "set_motion")).toEqual([]);

  // Read again, it is the one there was.
  await list.selectOption({ label: "Performance" });
  const reads = async () => (await calls(page)).filter(({ cmd }) => cmd === "display_settings").length;
  const before = await reads();
  await emitSettingsChanged(page, { keepMouseOff: false });
  await expect.poll(reads).toBeGreaterThan(before);
  await expect(page.getByRole("checkbox", { name: "Keep the mouse off the panel" })).not.toBeChecked();
  await expect(list).toHaveValue("performance");
});

test("the_switch_is_on_and_is_kept", async ({ page }) => {
  await openSettings(page);
  const box = page.getByRole("checkbox", { name: "Show the panel on this PC" });
  await expectExplained(box, "Off, Plinth goes on in the tray");
  await expect(box).toBeChecked();
  await expect(box).toBeInViewport({ ratio: 1 });

  await box.click();
  await expect.poll(() => lastArgs(page, "set_panel_on_screen")).toEqual({ on: false });
  await expect(box).not.toBeChecked();

  // The rest of the panel is still there, and changes with it off.
  await choice(page, "Left").click();
  await expect.poll(() => lastArgs(page, "set_sidebar_side")).toEqual({ side: "left" });
  await choice(page, SECOND).click();
  await expect.poll(() => lastSet(page)).toEqual({ monitor: "\\\\.\\DISPLAY2", fullScreen: false });
  await expect(page.getByRole("checkbox", { name: "Keep the mouse off the panel" })).toBeChecked();
  await expect(box).not.toBeChecked();
  // Nor does it come back when the settings are read again.
  const reads = async () => (await calls(page)).filter(({ cmd }) => cmd === "display_settings").length;
  const before = await reads();
  await emitSettingsChanged(page, { keepMouseOff: false });
  await expect.poll(reads).toBeGreaterThan(before);
  await expect(page.getByRole("checkbox", { name: "Keep the mouse off the panel" })).not.toBeChecked();
  await expect(box).not.toBeChecked();

  await box.click();
  await expect.poll(() => lastArgs(page, "set_panel_on_screen")).toEqual({ on: true });
  await expect(box).toBeChecked();
});

/** Nothing on this PC would unlock it, so the templates can be chosen again at once. */
test("a locked panel is unlocked as it goes off, and is back with the template chosen meanwhile", async ({ page }) => {
  await openListening(page, { locked: true, templates: { user: [RAID] } });
  const box = page.getByRole("checkbox", { name: "Show the panel on this PC" });
  await expect(picker(page)).toBeDisabled();
  await expect(waitingLine(page)).toHaveText(LOCKED);

  await box.click();
  await expect(box).not.toBeChecked();
  await expect(picker(page)).toBeEnabled();
  await expect(page.getByText(LOCKED)).toHaveCount(0);
  await picker(page).selectOption({ label: "raid" });
  await expect.poll(() => shownTemplate(page)).toBe("raid");

  await box.click();
  await expect(box).toBeChecked();
  await expect(picker(page)).toBeEnabled();
  await expect(page.getByText(LOCKED)).toHaveCount(0);
  expect(await shownTemplate(page)).toBe("raid");
  await expect(page.getByRole("alert")).toHaveCount(0);
});

test("a panel saved off opens with its switch off", async ({ page }) => {
  await openSettings(page, { saved: { onScreen: false } });
  await expect(page.getByRole("checkbox", { name: "Show the panel on this PC" })).not.toBeChecked();
  expect(await lastArgs(page, "set_panel_on_screen")).toBeUndefined();
});

test("settings keeps the mouse off the panel until it is unchecked", async ({ page }) => {
  await page.goto("/#settings");
  const box = page.getByRole("checkbox", { name: "Keep the mouse off the panel" });
  await expect(box).toBeChecked();
  // By its box: that of the windows, which came later, may say the same.
  const hint = page.locator(".settings-window__setting", { has: box }).locator(".settings-window__hints");
  await expect(hint).toHaveText("Only while the panel is full screen, on a display that is not the main one");
  await expect(hint).toBeVisible();

  await box.uncheck();
  await expect
    .poll(async () => (await calls(page)).filter((c) => c.cmd === "set_keep_mouse_off").at(-1)?.args)
    .toEqual({ on: false });
  await expect(box).not.toBeChecked();
});

test("settings keeps the windows off the panel until it is unchecked", async ({ page }) => {
  await page.goto("/#settings");
  const box = page.getByRole("checkbox", { name: "Keep windows off the panel" });
  await expect(box).toBeChecked();
  await expect(box).toHaveAccessibleDescription(/full screen/);
  // Right under that of the mouse.
  // That of the panel itself, which came later, is over both.
  const [shown, mouse, windows] = await page.locator(".settings-window__switch-label").all();
  await expect(shown).toHaveText("Show the panel on this PC");
  await expect(mouse).toHaveText("Keep the mouse off the panel");
  await expect(windows).toHaveText("Keep windows off the panel");
  expect((await windows.boundingBox())!.y).toBeGreaterThan((await mouse.boundingBox())!.y);

  await box.uncheck();
  await expect.poll(() => lastArgs(page, "set_keep_windows_off")).toEqual({ on: false });
  await expect(box).not.toBeChecked();
  await box.check();
  await expect.poll(() => lastArgs(page, "set_keep_windows_off")).toEqual({ on: true });
  await expect(box).toBeChecked();
  expect(await lastArgs(page, "set_keep_mouse_off")).toBeUndefined();
});

/** The setting of the language: its name ends with `Language` whatever the one Plinth speaks. */
const language = (page: Page): Locator => page.getByRole("combobox", { name: /\bLanguage$/ });

/** What there is to choose in it, and the one that is chosen. */
const languagesListed = (page: Page): Promise<{ all: string[]; chosen: string | undefined }> =>
  language(page).evaluate((select: HTMLSelectElement) => ({
    all: [...select.options].map((option) => option.text),
    chosen: select.selectedOptions[0]?.text,
  }));

/** The languages by their own names. */
const OWN_NAMES = [
  "English",
  "Español",
  "Português (Brasil)",
  "Français",
  "Deutsch",
  "Polski",
  "Русский",
  "简体中文",
  "日本語",
  "한국어",
];

test("with a single language there is no setting for it", async ({ page }) => {
  await openSettings(page);
  // It has been asked for, so it is not that it has yet to come.
  await expect.poll(async () => (await calls(page)).filter(({ cmd }) => cmd === "language_settings").length).toBeGreaterThan(0);
  await expect(language(page)).toHaveCount(0);
  await expect(page.getByText(/Language/)).toHaveCount(0);
});

test("the language is the one of the system, or any of the ten by its own name", async ({ page }) => {
  await openSettings(page, { language: { offered: TEN_LANGUAGES } });
  await expect(language(page)).toBeVisible();
  expect(await languagesListed(page)).toEqual({
    all: ["System default (English)", ...OWN_NAMES],
    chosen: "System default (English)",
  });

  await language(page).selectOption({ label: "Español" });
  await expect.poll(() => lastArgs(page, "set_language")).toEqual({ tag: "es" });
  await expect.poll(async () => (await languagesListed(page)).chosen).toBe("Español");
  // The window speaks it, and the word to find the setting by is still there.
  await expect(language(page)).toHaveAccessibleName("Idioma · Language");
  await expect(page.locator("html")).toHaveAttribute("lang", "es");
  const { all } = await languagesListed(page);
  expect(all.slice(1)).toEqual(OWN_NAMES);
  expect(all[0]).toContain("(English)");
  expect(all[0]).not.toContain("System default");

  // And back to the one of the system.
  await language(page).selectOption({ index: 0 });
  await expect.poll(() => lastArgs(page, "set_language")).toEqual({ tag: null });
  await expect.poll(() => languagesListed(page)).toEqual({
    all: ["System default (English)", ...OWN_NAMES],
    chosen: "System default (English)",
  });
  await expect(page.locator("html")).toHaveAttribute("lang", "en");
});

test("the setting says which language the system has, and which is chosen", async ({ page }) => {
  await openSettings(page, { language: { offered: TEN_LANGUAGES, system: "ja", chosen: "en" } });
  expect(await languagesListed(page)).toEqual({ all: ["System default (日本語)", ...OWN_NAMES], chosen: "English" });
});

test("a language that is refused is told at the foot, and the one there was stays", async ({ page }) => {
  await openSettings(page, { language: { offered: TEN_LANGUAGES } });
  await page.evaluate(() => {
    type Internals = { invoke: (cmd: string, args: unknown) => Promise<unknown> };
    const internals = (window as unknown as { __TAURI_INTERNALS__: Internals }).__TAURI_INTERNALS__;
    const { invoke } = internals;
    internals.invoke = (cmd, args) =>
      cmd === "set_language" ? Promise.reject({ message: "prefs.json could not be written", original: null }) : invoke(cmd, args);
  });
  await language(page).selectOption({ label: "Español" });
  await expect(page.getByRole("alert")).toHaveText("prefs.json could not be written");
  await expect.poll(async () => (await languagesListed(page)).chosen).toBe("System default (English)");
  await expect(page.locator("html")).toHaveAttribute("lang", "en");
});

test("the language chosen in the settings changes the dialog that is on the panel", async ({ page, context }) => {
  const panel = await context.newPage();
  await panel.setViewportSize({ width: 900, height: 300 });
  const options = { language: { offered: TEN_LANGUAGES } };
  await installFakeBackend(panel, options);
  await panel.goto("/");
  await panel.getByRole("button", { name: "Quit", exact: true }).click();
  const dialog = panel.getByRole("alertdialog");
  await expect(dialog).toHaveAccessibleName("Quit Plinth?");

  await openSettings(page, options);
  await language(page).selectOption({ label: "Español" });
  await expect.poll(() => lastArgs(page, "set_language")).toEqual({ tag: "es" });
  // Each page has its own backend: the one of the panel hears of what the settings sent.
  const { tag } = (await lastArgs(page, "set_language")) as { tag: string };
  await emitLanguageChanged(panel, tag);

  await expect(dialog).toHaveAccessibleName("¿Salir de Plinth?");
  await expect(dialog.getByRole("button")).toHaveText(["Cancelar", "Salir"]);
  await expect(panel.locator("html")).toHaveAttribute("lang", "es");
  // The buttons of the template are still its own.
  await expect(panel.locator(".sidebar").getByRole("button", { name: "Quit", exact: true })).toHaveCount(1);
});

/** The last thing of the settings, whatever the language. */
const contrastCheck = (page: Page): Locator => page.locator(".settings-window__options .import-view__notes");

/** What `template_checks` says of a template of Plinth: it has every text in the ten. */
const IN_THE_TEN = TEN_LANGUAGES.map(({ tag }) => ({ tag, missing: 0 }));

/**
 * Opens Plinth settings in the language `tag`, the one of the system unless `options` says one is
 * chosen, with the ten to choose from and on a template that is in the ten, and waits until all of
 * it is painted. Nothing in it is looked for by its text.
 */
async function openSpeaking(page: Page, tag: string, options: FakeOptions = {}): Promise<void> {
  await installFakeBackend(page, { language: { offered: TEN_LANGUAGES, system: tag }, languages: IN_THE_TEN, ...options });
  await page.goto(`/?lang=${tag}#settings`);
  await expect(language(page)).toBeVisible();
  await expect(page.locator(".settings-window__template select")).toBeVisible();
  // With the plugins after the applications: five entries.
  await expect(menuEntries(page)).toHaveCount(5);
  await expect(page.locator(".display-map")).toBeVisible();
  await expect(contrastCheck(page)).toBeVisible();
  await expect(miniature(page)).toBeVisible();
  await expect(page.locator("main.settings-window")).toHaveCSS("background-color", "rgb(17, 18, 26)");
  await page.evaluate(async () => {
    await document.fonts.ready;
    await new Promise((done) => requestAnimationFrame(() => requestAnimationFrame(done)));
  });
}

/** The entries of the menu, whatever the language: the panel, the buttons and the applications. */
const menuEntries = (page: Page): Locator => page.locator(".settings-window__menu button");

test("a window that opens in Spanish is never painted in English first", async ({ page }) => {
  await page.addInitScript(() => {
    const seen = { langs: [] as string[], names: [] as string[] };
    Object.assign(window, { __seen: seen });
    const look = () => {
      const root = document.getElementById("root");
      if (root === null || root.childNodes.length === 0) return;
      const lang = document.documentElement.lang;
      if (seen.langs.at(-1) !== lang) seen.langs.push(lang);
      for (const label of document.querySelectorAll("select")) {
        const name = label.labels?.[0]?.textContent ?? label.getAttribute("aria-label") ?? "";
        const said = `${name} ${label.options[0]?.text ?? ""}`;
        if (/Language/.test(said) && seen.names.at(-1) !== said) seen.names.push(said);
      }
    };
    new MutationObserver(look).observe(document, { childList: true, subtree: true, characterData: true, attributes: true });
    const everyFrame = () => {
      look();
      requestAnimationFrame(everyFrame);
    };
    requestAnimationFrame(everyFrame);
  });
  await openSpeaking(page, "es", { language: { offered: TEN_LANGUAGES, chosen: "es" } });
  await expect(language(page)).toHaveAccessibleName("Idioma · Language");
  const seen = await page.evaluate(
    () => (window as unknown as { __seen: { langs: string[]; names: string[] } }).__seen,
  );
  expect(seen.langs).toEqual(["es"]);
  expect(seen.names.length).toBeGreaterThan(0);
  expect(seen.names.filter((name) => !name.includes("Idioma") || name.includes("System default"))).toEqual([]);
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

/**
 * Opens Plinth settings as `openSettings` does, with the panel drawn, and already listening to what
 * Rust announces: the templates, the settings and the small panel, each on its own, and whatever
 * else of the window follows the same.
 */
async function openListening(page: Page, options: FakeOptions): Promise<void> {
  await openSettings(page, options);
  await expect(miniature(page)).toBeVisible();
  await expect
    .poll(async () => {
      const heard = (await calls(page))
        .filter(({ cmd }) => cmd === "plugin:event|listen")
        .map(({ args }) => (args as { event: string }).event);
      return heard.sort();
    })
    .toEqual([
      "language-changed",
      ...Array(3).fill("panel-changed"),
      "panel-readings",
      ...Array(3).fill("settings-changed"),
      "settings-close-asked",
      // That its window may have more room.
      "settings-room",
    ]);
}

/** How many times wider than high the small panel is. */
const shapeOf = async (page: Page): Promise<number> => {
  const { width, height } = (await page.locator(".panel-miniature").boundingBox())!;
  return width / height;
};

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
    { id: "\\\\.\\DISPLAY2", name: "DISPLAY2", x: 1920, y: 0, width: 1440, height: 2560, scale: 1, primary: false },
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
  await expect.poll(() => shapeOf(page)).toBeCloseTo(900 / 300, 1);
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
  await expect.poll(() => shapeOf(page)).toBeCloseTo(1920 / 480, 1);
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
  // The panel is drawn as it is, the window, and not as it was asked.
  await expect.poll(() => shapeOf(page)).toBeCloseTo(900 / 300, 1);
});

/** The three displays, with the names the system gives them. */
const NAMED = [
  { ...WIDE, name: "C49RG9x" },
  { ...ABOVE, name: "LG FHD" },
  { ...TOUCH, name: "ZeroMOD" },
];

test("the displays are called by their names, in the map and in the line that says where the panel is", async ({
  page,
}) => {
  await openSettings(page, { displays: NAMED });
  await expect(drawnDisplays(page)).toHaveText(["C49RG9x · main", "LG FHD", "ZeroMOD"]);
  await expect(page.getByText("Window on C49RG9x", { exact: true })).toBeVisible();

  await choice(page, "ZeroMOD, 1920 × 480").click();

  // It is still saved by its `id`.
  await expect.poll(() => lastSet(page)).toEqual({ monitor: TOUCH.id, fullScreen: false });
  await expect(page.getByText("Window on ZeroMOD", { exact: true })).toBeVisible();
  await choice(page, "Full screen").click();
  await expect(page.getByText("Full screen on ZeroMOD", { exact: true })).toBeVisible();
  await expect(page.getByText(/DISPLAY\d/)).toHaveCount(0);
  expect(await cutTexts(page)).toEqual([]);
});

test("a display with a name that no template fits is told by it", async ({ page }) => {
  await openListening(page, { displays: NAMED, saved: { monitor: TOUCH.id, fullScreen: true } });

  const low = { ...NAMED[2], width: 640, height: 160 };
  await emitDisplaysChanged(page, [NAMED[0], NAMED[1], low], { monitor: WIDE.id, fullScreen: false });

  await expect(page.getByText("No template fits ZeroMOD. The panel is a window on the main display.")).toBeVisible();
  await expect(page.getByText("Window on C49RG9x", { exact: true })).toBeVisible();
});

test("a display that goes away is missed by its number, since its name is not saved", async ({ page }) => {
  await openListening(page, { displays: NAMED, saved: { monitor: TOUCH.id, fullScreen: true } });
  await expect(page.getByRole("radio", { name: "ZeroMOD, 1920 × 480" })).toBeChecked();

  await emitDisplaysChanged(page, NAMED.slice(0, 2));

  await expect(page.getByRole("radio", { name: "DISPLAY2 · not connected" })).toBeChecked();
  await expect(page.getByText(/ZeroMOD/)).toHaveCount(0);
  await expect(drawnDisplays(page)).toHaveText(["C49RG9x · main", "LG FHD"]);
  await expect(page.getByText("Window on C49RG9x", { exact: true })).toBeVisible();
});

test("a name of 40 letters stays inside its display", async ({ page }) => {
  const long = "Ultrawide Curved Gaming Monitor UltraHDR";
  expect(long).toHaveLength(40);
  await giveWindow(page);
  await openSettings(page, { displays: THREE_DISPLAYS.map((display) => ({ ...display, name: long })) });

  const displays = page.locator(".display-map__display");
  await expect(displays).toHaveCount(3);
  for (const [index, { width, height, primary }] of THREE_DISPLAYS.entries()) {
    const display = displays.nth(index);
    const name = display.locator(".display-map__name");
    const size = display.locator(".display-map__size");
    await expect(name).toHaveText(primary ? `${long} · main` : long);
    const around = (await display.boundingBox())!;
    for (const [what, text] of [["name", name], ["resolution", size]] as const) {
      const box = (await text.boundingBox())!;
      const where = `the ${what} of display ${index + 1}`;
      expect(box.x, where).toBeGreaterThanOrEqual(around.x);
      expect(box.x + box.width, where).toBeLessThanOrEqual(around.x + around.width);
      expect(box.y, where).toBeGreaterThanOrEqual(around.y);
      expect(box.y + box.height, where).toBeLessThanOrEqual(around.y + around.height);
    }
    // The whole name is in the title of its label.
    const whole = `${long}, ${width} × ${height}${primary ? ", main display" : ""}`;
    await expect(display).toHaveAttribute("title", whole);
  }

  // The narrow ones cut it with an ellipsis, in one line.
  for (const index of [1, 2]) {
    const name = displays.nth(index).locator(".display-map__name");
    expect(await name.evaluate((element) => element.scrollWidth - element.clientWidth)).toBeGreaterThan(0);
    await expect(name).toHaveCSS("text-overflow", "ellipsis");
    await expect(name).toHaveCSS("overflow-x", "hidden");
    await expect(name).toHaveCSS("white-space", "nowrap");
  }
  // And the line under the map says it whole.
  await expect(page.getByText(`Window on ${long}`, { exact: true })).toBeInViewport({ ratio: 1 });
  await expectNothingOverflows(page);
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
    "danger_key · color.button.text.rest on color.button.background.rest · 2.0:1 (needs 4.5:1)",
    "theme · color.button.border on color.sidebar.background · 1.5:1 (needs 3:1)",
  ]);
  // A warning, not a refusal: nothing is shown as an error.
  await expect(page.getByRole("alert")).toHaveCount(0);

  // Another template picked in the tray is checked again.
  await emitPanelChanged(page);
  await expect(check.getByText("No contrast problems")).toBeVisible();
  await expect(check.getByRole("listitem")).toHaveCount(0);
});

test("the review of the template says what is wrong with a widget, by its name in the file", async ({ page }) => {
  const sinal: WidgetCheck = { widget: "performance-meter", kind: "unknownPart", look: "radar", part: "sinal" };
  await openSpeaking(page, "es", { widgetChecks: [sinal] });
  const check = page.getByRole("region", { name: "Revisión de la plantilla" });
  await expect(check.getByRole("listitem")).toHaveText(["performance-meter: radar no tiene «sinal»"]);
  // It is a warning: the template is used, and nothing is shown as an error.
  await expect(check.getByText("Sin problemas de contraste")).toBeVisible();
  await expect(page.getByRole("alert")).toHaveCount(0);

  // Mended and picked again, it has nothing to say.
  await emitPanelChanged(page);
  await expect(check.getByRole("listitem")).toHaveCount(0);
});

test("settings lists the languages of the template and what each one lacks, and the panel says nothing", async ({ page, context }) => {
  const options: FakeOptions = {
    languages: [
      { tag: "en", missing: 0 },
      { tag: "es", missing: 0 },
      { tag: "fr", missing: 3 },
      { tag: "ja", missing: 1 },
    ],
  };
  await openSettings(page, options);
  const check = page.getByRole("region", { name: "Template check" });
  await expect(check.getByText("Languages: English, Spanish, French, Japanese", { exact: true })).toBeVisible();
  await expect(check.getByRole("listitem")).toHaveText(["French: 3 texts missing", "Japanese: 1 text missing"]);
  await expect(check.getByText("No contrast problems")).toBeVisible();
  await expect(page.getByRole("alert")).toHaveCount(0);

  const panel = await context.newPage();
  await panel.setViewportSize({ width: 900, height: 300 });
  await installFakeBackend(panel, options);
  await panel.goto("/");
  await expect(panel.getByRole("button", { name: "Volume up" })).toBeVisible();
  await expect(panel.getByText(/missing|Languages/)).toHaveCount(0);
});

// --- The panel drawn small under the map ---

type Box = { left: number; top: number; width: number; height: number };

/** What is measured of a panel: itself, its sidebar, its page and every button, in this order. */
const PARTS = [".sidebar", ".page", ".plinth-button"];

/** The boxes of `panel` and of its parts, from its corner, once the page on it has come in, as large as if it were `width` wide. */
async function partsOf(panel: Locator, width: number): Promise<Box[]> {
  await expect(panel.locator(".page-slide")).toHaveCSS("opacity", "1");
  return panel.evaluate(
    (element, { parts, width }) => {
      const from = element.getBoundingClientRect();
      const times = width / from.width;
      return [element, ...parts.flatMap((part) => [...element.querySelectorAll(part)])].map((each) => {
        const box = each.getBoundingClientRect();
        return {
          left: (box.left - from.left) * times,
          top: (box.top - from.top) * times,
          width: box.width * times,
          height: box.height * times,
        };
      });
    },
    { parts: PARTS, width },
  );
}

/** The panel in its own window, of `size`, on the backend of `options`. */
async function openPanel(context: BrowserContext, size: { width: number; height: number }, options: FakeOptions) {
  const page = await context.newPage();
  await page.setViewportSize(size);
  await installFakeBackend(page, options);
  await page.goto("/");
  await expect(page.locator(".panel")).toBeVisible();
  return page;
}

for (const { size, options } of [
  { size: { width: 900, height: 300 }, options: { displays: THREE_DISPLAYS } },
  {
    size: { width: 1920, height: 480 },
    options: { displays: THREE_DISPLAYS, saved: { monitor: TOUCH.id, fullScreen: true } },
  },
]) {
  test(`the small panel is the one of ${size.width} × ${size.height}, to scale`, async ({ page, context }) => {
    const real = await partsOf((await openPanel(context, size, options)).locator(".panel"), size.width);
    // The panel, its sidebar, its page, the two keys and the three buttons.
    expect(real).toHaveLength(8);
    expect(real[0]).toEqual({ left: 0, top: 0, ...size });

    await openListening(page, options);
    const small = await partsOf(miniature(page), size.width);
    expect(small).toHaveLength(real.length);
    for (const [index, box] of small.entries()) {
      for (const side of ["left", "top", "width", "height"] as const) {
        expect(Math.abs(box[side] - real[index][side]), `${side} of the part ${index}`).toBeLessThan(1);
      }
    }

    // It is small, and all of it is in the column, under the line that says where it is.
    const picture = (await page.locator(".panel-miniature").boundingBox())!;
    const column = (await page.locator(".settings-window__map").boundingBox())!;
    const line = (await page.locator(".settings-window__where").boundingBox())!;
    const drawn = (await miniature(page).boundingBox())!;
    expect(Math.abs(drawn.width - picture.width)).toBeLessThan(1);
    expect(Math.abs(drawn.height - picture.height)).toBeLessThan(1);
    expect(picture.width).toBeLessThan(size.width / 2);
    expect(picture.width).toBeGreaterThan(column.width / 2);
    expect(picture.y).toBeGreaterThanOrEqual(line.y + line.height);
    expect(picture.x).toBeGreaterThanOrEqual(column.x);
    expect(picture.x + picture.width).toBeLessThanOrEqual(column.x + column.width);
    expect(picture.y + picture.height).toBeLessThanOrEqual(column.y + column.height);
  });
}

test("the letters of the window do not reach the small panel", async ({ page, context }) => {
  const options = { displays: THREE_DISPLAYS };
  const letters = (panel: Locator) =>
    panel.evaluate((element) =>
      [element, ...element.querySelectorAll("*")].map((each) => {
        const { font, lineHeight, color } = getComputedStyle(each);
        return `${each.className} · ${font} · ${lineHeight} · ${color}`;
      }),
    );
  const real = await letters((await openPanel(context, { width: 900, height: 300 }, options)).locator(".panel"));
  await openListening(page, options);
  expect(await letters(miniature(page))).toEqual(real);
});

test("nothing of the small panel can be pressed", async ({ page, context }) => {
  /** Presses and drags with the mouse over `panel`, and tries each of its buttons with the keyboard. */
  const tryAll = async (on: Page, panel: Locator) => {
    const buttons = panel.locator("button");
    await expect(buttons).toHaveCount(5);
    const places = await buttons.evaluateAll((all) =>
      all.map((button) => {
        const { left, top, width, height } = button.getBoundingClientRect();
        return { x: left + width / 2, y: top + height / 2 };
      }),
    );
    for (const { x, y } of places) await on.mouse.click(x, y);
    for (const index of places.keys()) {
      await buttons.nth(index).evaluate((button: HTMLElement) => button.focus());
      await on.keyboard.press("Enter");
      await on.keyboard.press("Space");
    }
    const { x, y, width, height } = (await panel.boundingBox())!;
    await on.mouse.move(x + width * 0.6, y + height * 0.9);
    await on.mouse.down();
    await on.mouse.move(x + width * 0.1, y + height * 0.9, { steps: 10 });
    await on.mouse.up();
    await on.waitForTimeout(300);
  };

  // The same on the panel itself does send: a press with the mouse and with the keyboard.
  const real = await openPanel(context, { width: 900, height: 300 }, {});
  const sent = async (on: Page) => (await calls(on)).filter(({ cmd }) => cmd === "press").length;
  await real.getByRole("button", { name: "Volume up" }).click();
  await expect.poll(() => sent(real)).toBe(1);
  await real.getByRole("button", { name: "Volume down" }).focus();
  await real.keyboard.press("Enter");
  await expect.poll(() => sent(real)).toBe(2);

  await openListening(page, {});
  const before = await calls(page);
  await tryAll(page, miniature(page));
  expect((await calls(page)).slice(before.length)).toEqual([]);
  await expect(page.getByRole("alertdialog")).toHaveCount(0);
  await expect(miniature(page).locator(":focus")).toHaveCount(0);
});

/** The width the first key of the small panel has at its real size, of a panel `width` wide. */
const keyWidth = async (page: Page, width = 900): Promise<number> => (await partsOf(miniature(page), width))[3].width;

test("the small panel follows the side of the sidebar, the layout and the key size", async ({ page }) => {
  await openListening(page, {});
  const sides = async () => {
    const [, sidebar, area] = await partsOf(miniature(page), 900);
    return sidebar.left < area.left ? "left" : "right";
  };
  expect(await sides()).toBe("right");
  await choice(page, "Left").click();
  await expect.poll(sides).toBe("left");
  await choice(page, "Right").click();
  await expect.poll(sides).toBe("right");

  // Two keys share the page, until they have the size of the setting.
  expect(await keyWidth(page)).toBeGreaterThan(200);
  await choice(page, "Fixed keys").click();
  await expect.poll(() => keyWidth(page)).toBeCloseTo(80, 0);
  await choice(page, "Large").click();
  await expect.poll(() => keyWidth(page)).toBeCloseTo(96, 0);
  await choice(page, "Small").click();
  await expect.poll(() => keyWidth(page)).toBeCloseTo(64, 0);
  await choice(page, "Fill screen").click();
  await expect.poll(() => keyWidth(page)).toBeGreaterThan(200);
});

/** A template of one page with `count` keys in a row. */
const inARow = (count: number): FakeOptions => ({
  pages: [Array.from({ length: count }, (_, col) => game(`k${col}`, `K${col}`, 0, col))],
});

test("another layout or another template changes the keys that fit and those of the small panel", async ({ page }) => {
  // Seven keys in a row fit the window with `Large` keys, and nine only with `Small` ones.
  await openListening(page, { ...inARow(7), saved: { keySize: "large", layout: "fill" } });
  const size = (name: string) => page.getByRole("radio", { name, exact: true });
  const fits = (text: string) => expect(page.locator("#fit-hint")).toHaveText(`Your panel fits up to ${text}`);

  // Seven keys share the 756px inside the page's padding: 6 gaps of 8px and 101px each.
  await fits("4 rows × 10 keys");
  await expect(size("Large")).toBeChecked();
  await expect(size("Large")).toBeDisabled();
  await expect.poll(() => keyWidth(page)).toBeCloseTo(708 / 7, 0);

  await choice(page, "Fixed keys").click();
  await fits("2 rows × 7 keys");
  await expect(size("Large")).toBeChecked();
  await expect(size("Large")).toBeEnabled();
  await expect.poll(() => keyWidth(page)).toBeCloseTo(96, 0);

  // The template changes: the largest that fits is used, and shown.
  await emitPanelChanged(page, inARow(9));
  await fits("4 rows × 10 keys");
  await expect(size("Small")).toBeChecked();
  await expect.poll(() => keyWidth(page)).toBeCloseTo(64, 0);

  // The chosen one comes back with a template it fits.
  await emitPanelChanged(page, inARow(7));
  await fits("2 rows × 7 keys");
  await expect(size("Large")).toBeChecked();
  await expect.poll(() => keyWidth(page)).toBeCloseTo(96, 0);

  await choice(page, "Fill screen").click();
  await fits("4 rows × 10 keys");
  await expect.poll(() => keyWidth(page)).toBeCloseTo(708 / 7, 0);
  // The user never chose another size.
  expect((await calls(page)).filter(({ cmd }) => cmd === "set_key_size")).toEqual([]);
});

/** `inARow(count)` with a theme whose keys are at least as large as `Large`. */
const withItsOwnKeys = (count: number): FakeOptions => ({
  ...inARow(count),
  theme: { ...defaultTheme.vars, "--plinth-size-button-min": "96px" },
});

/** The key sizes the window sent, in order. */
const sizesSent = async (page: Page): Promise<unknown[]> =>
  (await calls(page)).filter(({ cmd }) => cmd === "set_key_size").map(({ args }) => args);

/** Until `Key size` says `line`, with `checked` checked and only the sizes of `enabled` to be picked. */
async function expectKeySize(page: Page, line: string, checked: string, enabled: string[]): Promise<void> {
  await expect(page.locator("#key-size-hint")).toHaveText(line);
  const sizes = page.getByRole("group", { name: "Key size" }).getByRole("radio");
  await expect
    .poll(() =>
      sizes.evaluateAll((inputs: HTMLInputElement[]) => {
        const names = (some: HTMLInputElement[]) => some.map((input) => input.closest("label")?.textContent);
        return { checked: names(inputs.filter((i) => i.checked)), enabled: names(inputs.filter((i) => !i.disabled)) };
      }),
    )
    .toEqual({ checked: [checked], enabled });
}

test("the key sizes that fit and their line follow the template", async ({ page }) => {
  await openListening(page, { ...inARow(9), saved: { keySize: "large", layout: "fixed" } });
  await expectKeySize(page, "Only Small fits here. Large returns where it fits", "Small", ["Small"]);

  await emitPanelChanged(page, inARow(8));
  await expectKeySize(page, "Large is too big here. It returns where it fits", "Medium", ["Small", "Medium"]);
  await emitPanelChanged(page, inARow(7));
  await expectKeySize(page, "The size of every key", "Large", ["Small", "Medium", "Large"]);
  await emitPanelChanged(page, withItsOwnKeys(7));
  await expectKeySize(page, "This template sets its own key size", "Large", []);
  await emitPanelChanged(page, inARow(9));
  await expectKeySize(page, "Only Small fits here. Large returns where it fits", "Small", ["Small"]);

  // The window only followed, and the panel says nothing of it.
  expect(await sizesSent(page)).toEqual([]);
  await expect(page.getByRole("alert")).toHaveCount(0);
});

test("the key sizes that fit and their line follow the display", async ({ page }) => {
  await openListening(page, {
    ...inARow(9),
    displays: THREE_DISPLAYS,
    saved: { monitor: TOUCH.id, fullScreen: true, keySize: "medium", layout: "fixed" },
  });
  await expectKeySize(page, "The size of every key", "Medium", ["Small", "Medium", "Large"]);

  // Its display goes away, and the panel is the window meanwhile.
  await emitDisplaysChanged(page, [WIDE, ABOVE]);
  await expectKeySize(page, "Only Small fits here. Medium returns where it fits", "Small", ["Small"]);
  await emitDisplaysChanged(page, THREE_DISPLAYS);
  await expectKeySize(page, "The size of every key", "Medium", ["Small", "Medium", "Large"]);

  // The same when it is the user who moves the panel.
  await choice(page, "Window").click();
  await expectKeySize(page, "Only Small fits here. Medium returns where it fits", "Small", ["Small"]);
  await choice(page, "Full screen").click();
  await expectKeySize(page, "The size of every key", "Medium", ["Small", "Medium", "Large"]);
  expect(await sizesSent(page)).toEqual([]);
});

for (const [how, pickAgain] of [
  ["the mouse", (page: Page) => choice(page, "Small").click()],
  [
    "the space bar",
    async (page: Page) => {
      await page.getByRole("radio", { name: "Small", exact: true }).focus();
      await page.keyboard.press("Space");
    },
  ],
] as const) {
  test(`the key size in use picked with ${how} is the chosen one from then on`, async ({ page }) => {
    await openListening(page, { ...inARow(9), saved: { keySize: "large", layout: "fixed" } });
    await expectKeySize(page, "Only Small fits here. Large returns where it fits", "Small", ["Small"]);

    await pickAgain(page);
    await expectKeySize(page, "Only Small fits here", "Small", ["Small"]);
    expect(await sizesSent(page)).toEqual([{ keySize: "small" }]);
    // Once more, there is nothing to change.
    await pickAgain(page);
    // Whatever that sent would be before this one.
    await animations(page).selectOption({ label: "Reduce motion" });
    await expect.poll(() => lastArgs(page, "set_motion")).toEqual({ motion: "reduced" });
    expect(await sizesSent(page)).toEqual([{ keySize: "small" }]);

    // `Large` was forgotten: it does not come back where it fits.
    await emitPanelChanged(page, inARow(7));
    await expectKeySize(page, "The size of every key", "Small", ["Small", "Medium", "Large"]);
    await expect.poll(() => keyWidth(page)).toBeCloseTo(64, 0);
  });
}

test("the arrows go over the key sizes that do not fit", async ({ page }) => {
  await openListening(page, { ...inARow(8), saved: { keySize: "medium", layout: "fixed" } });
  const size = (name: string) => page.getByRole("radio", { name, exact: true });
  await expectKeySize(page, "Large is too big here", "Medium", ["Small", "Medium"]);

  // From the last that fits to the first, and back.
  await size("Medium").focus();
  await page.keyboard.press("ArrowRight");
  await expectKeySize(page, "Large is too big here", "Small", ["Small", "Medium"]);
  await expect(size("Small")).toBeFocused();
  await page.keyboard.press("ArrowLeft");
  await expectKeySize(page, "Large is too big here", "Medium", ["Small", "Medium"]);
  await expect(size("Medium")).toBeFocused();
  expect(await sizesSent(page)).toEqual([{ keySize: "small" }, { keySize: "medium" }]);
});

test("the space bar on the checked Window gives a missing display up", async ({ page }) => {
  await openListening(page, {
    displays: THREE_DISPLAYS,
    saved: { monitor: "\\\\.\\DISPLAY9", fullScreen: false },
  });
  const asWindow = page.getByRole("radio", { name: "Window", exact: true });
  await expect(page.getByRole("radio", { name: "DISPLAY9 · not connected" })).toBeChecked();
  await expect(asWindow).toBeChecked();

  await asWindow.focus();
  await page.keyboard.press("Space");

  await expect(page.getByText(/not connected/)).toHaveCount(0);
  await expect(page.getByRole("radio", { name: "DISPLAY1, 5120 × 1440, main display" })).toBeChecked();
  const places = (await calls(page)).filter(({ cmd }) => cmd === "set_display_settings").map(({ args }) => args);
  expect(places).toEqual([{ monitor: null, fullScreen: false }]);
});

test("the small panel follows its display, and whether it fills it", async ({ page }) => {
  await openListening(page, { displays: THREE_DISPLAYS });
  await expect.poll(() => shapeOf(page)).toBeCloseTo(900 / 300, 1);
  await choice(page, "Full screen").click();
  await expect.poll(() => shapeOf(page)).toBeCloseTo(5120 / 1440, 1);
  await choice(page, TOUCH_NAME).click();
  await expect.poll(() => shapeOf(page)).toBeCloseTo(1920 / 480, 1);
  // Drawn at its new size inside too, not only in a box of another shape: the sidebar keeps its width.
  await expect.poll(async () => (await partsOf(miniature(page), 1920))[1].width).toBeCloseTo(128, 0);
  await choice(page, "DISPLAY6, 1920 × 1080").click();
  await expect.poll(() => shapeOf(page)).toBeCloseTo(1920 / 1080, 1);
  await choice(page, "Window").click();
  await expect.poll(() => shapeOf(page)).toBeCloseTo(900 / 300, 1);
  await expect.poll(async () => (await partsOf(miniature(page), 900))[1].width).toBeCloseTo(128, 0);

  // The display it fills changes its resolution.
  await choice(page, TOUCH_NAME).click();
  await choice(page, "Full screen").click();
  await expect.poll(() => shapeOf(page)).toBeCloseTo(1920 / 480, 1);
  await emitDisplaysChanged(page, [WIDE, ABOVE, { ...TOUCH, width: 1280, height: 720 }]);
  await expect.poll(() => shapeOf(page)).toBeCloseTo(1280 / 720, 1);
});

test("the small panel follows the template and what its keys read", async ({ page }) => {
  await openListening(page, {});
  const labels = miniature(page).locator(".page .plinth-button__label");
  await expect(labels).toHaveText(["Volume up", "Volume down"]);

  const template = {
    pages: [[game("mail", "Mail", 0, 0), readout("time", "13:05", 0, 1)]],
    sidebar: [app("lock", "Lock", "toggle_lock", 0)],
    theme: { ...defaultTheme.vars, "--plinth-color-panel-background": "#ff00ff" },
  };
  await emitPanelChanged(page, template);
  await expect(labels).toHaveText(["Mail", "13:05"]);
  await expect(miniature(page).locator(".sidebar button")).toHaveCount(1);
  await expect(miniature(page)).toHaveCSS("background-color", "rgb(255, 0, 255)");

  await emitReadings(page, { time: "13:06" });
  await expect(labels).toHaveText(["Mail", "13:06"]);
});

test("the theme of the template stays inside the small panel", async ({ page }) => {
  // Every colour of the template is one the window has nowhere.
  const magenta = "#ff00ff";
  const theme = Object.fromEntries(
    Object.entries(defaultTheme.vars).map(([name, value]) => [name, name.includes("-color-") ? magenta : value]),
  );
  await openListening(page, { theme });
  await expect(miniature(page)).toHaveCSS("background-color", "rgb(255, 0, 255)");

  /** What is painted magenta: the small panel's parts, and the window's own. */
  const magentas = await page.locator("main.settings-window").evaluate((main) => {
    const painted = [main, ...main.querySelectorAll("*")].filter((element) => {
      const { color, backgroundColor, borderTopColor } = getComputedStyle(element);
      return [color, backgroundColor, borderTopColor].includes("rgb(255, 0, 255)");
    });
    const inside = painted.filter((element) => element.closest(".panel") !== null).length;
    return { inside, outside: painted.length - inside };
  });
  expect(magentas.inside).toBeGreaterThan(5);
  expect(magentas.outside).toBe(0);
});

/** Whether two captures of `element`, 700 ms apart, are the same. */
async function standsStill(page: Page, element: Locator): Promise<boolean> {
  const first = await element.screenshot();
  await page.waitForTimeout(700);
  return first.equals(await element.screenshot());
}

test("the small panel stands still though its background and its key move", async ({ page, context }) => {
  const uri = (markup: string) => `data:image/svg+xml;base64,${btoa(markup)}`;
  const [moving, still] = [uri(svgStills.smil.svg), uri(svgStills.smil.still)];
  const options: FakeOptions = {
    pages: [[{ ...game("browser", "Browser", 0, 0), imageId: "t1i1" }]],
    panelBackgroundId: "t1i0",
    images: { t1i0: moving, "t1i0-still": still, t1i1: moving, "t1i1-still": still },
    motion: "always",
  };
  /** Its background, and its key, each captured apart. */
  const partsWithImage = (panel: Locator) => [panel, panel.locator(".page .plinth-button")];

  // Both move on the panel itself.
  const real = await openPanel(context, { width: 900, height: 300 }, options);
  await expect(real.locator(".page-slide")).toHaveCSS("opacity", "1");
  for (const part of partsWithImage(real.locator(".panel"))) expect(await standsStill(real, part)).toBe(false);

  await openListening(page, options);
  const panel = miniature(page);
  const image = panel.locator(".page .plinth-button img");
  await expect(panel).toHaveCSS("background-image", `url("${still}")`);
  await expect(image).toHaveAttribute("src", still);
  await expect(panel.locator(".page-slide")).toHaveCSS("opacity", "1");
  await page.waitForTimeout(300);
  for (const part of partsWithImage(panel)) {
    expect(await standsStill(page, part), "two captures 700 ms apart are equal").toBe(true);
  }

  // At this size the movement would be seen too.
  await panel.evaluate((element: HTMLElement, moves) => {
    element.style.backgroundImage = `url("${moves}")`;
  }, moving);
  await expect.poll(() => standsStill(page, panel)).toBe(false);
});

/** A display standing on its side, the main one: the panel that fills it is as high as it can be. */
const ON_ITS_SIDE = { ...WIDE, width: 1440, height: 2560 };

for (const { name, options, told } of [
  {
    name: "a display is missing",
    options: { displays: THREE_DISPLAYS, saved: { monitor: "\\\\.\\DISPLAY9", fullScreen: true } },
    told: "The panel is a window on the main display until it is back.",
  },
  {
    name: "the panel fills a display on its side",
    options: { displays: [ON_ITS_SIDE], saved: { monitor: ON_ITS_SIDE.id, fullScreen: true } },
    told: "Full screen on DISPLAY1",
  },
] satisfies { name: string; options: FakeOptions; told: string }[]) {
  test(`with the column of the map full nothing overflows: ${name}`, async ({ page }) => {
    await giveWindow(page);
    await openListening(page, options);
    await expect(page.getByText(told, { exact: true })).toBeVisible();
    await expectNothingOverflows(page);
    expect(await cutTexts(page)).toEqual([]);
    await expect(page.locator(".panel-miniature")).toBeInViewport({ ratio: 1 });
  });
}

test("with the column of the map full nothing overflows: no template fits", async ({ page }) => {
  await giveWindow(page);
  await openListening(page, { displays: THREE_DISPLAYS, saved: { monitor: TOUCH.id, fullScreen: true } });
  // The displays as high as the map gets, with two lines more and the panel as a window.
  await emitDisplaysChanged(page, THREE_DISPLAYS, { monitor: WIDE.id, fullScreen: false });
  await expect(page.getByText(/^No template fits DISPLAY2/)).toBeVisible();
  await expect.poll(() => shapeOf(page)).toBeCloseTo(900 / 300, 1);
  await expectNothingOverflows(page);
  expect(await cutTexts(page)).toEqual([]);
  await expect(page.locator(".panel-miniature")).toBeInViewport({ ratio: 1 });
});

// --- The template, over the settings ---

/** The labels of the page of the small panel. */
const smallLabels = (page: Page): Locator => miniature(page).locator(".page .plinth-button__label");

/** A template of the user that shows one button, called `button`. */
const mine = (name: string, button: string): FakeTemplate => ({
  key: `${name}.yaml`,
  label: name,
  shows: { pages: [[game("only", button, 0, 0)]] },
});

const [RAID, WORK] = [mine("raid", "Ready check"), mine("work", "Mute")];

/** `RAID` as the one on the panel, or the one that waits, is told. */
const RAID_NAMED = { key: "raid.yaml", label: "raid" };

const BROKEN: FakeTemplate = {
  key: "broken.yaml",
  label: "broken (invalid)",
  refuse: "components `a` and `b` share a cell on page main",
};
const BROKEN_REFUSAL = "`broken` did not load: components `a` and `b` share a cell on page main";

/** The names of the templates of the group `name`, as they are listed. */
const listed = (page: Page, name: string): Promise<string[]> =>
  picker(page)
    .locator(`optgroup[label="${name}"] option`)
    .evaluateAll((options) => options.map((option) => (option as HTMLOptionElement).text));

/** The keys of the templates the window asked for, in order. */
const picked = async (page: Page): Promise<unknown[]> =>
  (await calls(page)).filter(({ cmd }) => cmd === "set_template").map(({ args }) => args);

/** The window comes to the front again. */
const comeBack = (page: Page) => page.evaluate(() => void window.dispatchEvent(new Event("focus")));

test("the templates are over the settings, in the two groups of the tray", async ({ page }) => {
  await openSettings(page, { templates: { user: [BROKEN, RAID] } });
  await expect.poll(() => shownTemplate(page)).toBe("Night Shift");
  expect(await listed(page, "Built-in")).toEqual(["Night Shift", "Features"]);
  expect(await listed(page, "My templates")).toEqual(["broken (invalid)", "raid"]);
  await expect(picker(page).locator("optgroup")).toHaveCount(2);
  // Its list, which the system draws, is dark as the window.
  await expect(picker(page)).toHaveCSS("color-scheme", "dark");

  const head = (await page.locator(".settings-window__head").boundingBox())!;
  const select = (await picker(page).boundingBox())!;
  const body = (await page.locator(".settings-window__body").boundingBox())!;
  expect(select.y).toBeGreaterThanOrEqual(head.y);
  expect(select.y + select.height).toBeLessThanOrEqual(head.y + head.height);
  expect(head.y + head.height).toBeLessThanOrEqual(body.y + 0.5);
  await expect(page.locator(".settings-window__waiting")).toHaveCount(0);
});

test("another template chosen is the one of the small panel at once", async ({ page }) => {
  await openListening(page, { templates: { user: [RAID, WORK] } });
  await expect(smallLabels(page)).toHaveText(["Volume up", "Volume down"]);

  await picker(page).selectOption({ label: "raid" });
  await expect(smallLabels(page)).toHaveText(["Ready check"]);
  await expect.poll(() => shownTemplate(page)).toBe("raid");
  expect(await picked(page)).toEqual([{ key: "raid.yaml" }]);

  await picker(page).selectOption({ label: "work" });
  await expect(smallLabels(page)).toHaveText(["Mute"]);
  await expect.poll(() => shownTemplate(page)).toBe("work");
  expect(await picked(page)).toEqual([{ key: "raid.yaml" }, { key: "work.yaml" }]);
  await expect(page.getByRole("alert")).toHaveCount(0);
});

test("a template picked in the tray is the one shown", async ({ page }) => {
  await openListening(page, { templates: { user: [RAID] } });
  await expect.poll(() => shownTemplate(page)).toBe("Night Shift");

  await emitTemplatePicked(page, "raid.yaml");
  await expect.poll(() => shownTemplate(page)).toBe("raid");
  await emitTemplatePicked(page, "builtin:features.yaml");
  await expect.poll(() => shownTemplate(page)).toBe("Features");
  // It only follows: it chooses nothing.
  expect(await picked(page)).toEqual([]);
});

test("a template that does not load says why at the foot, and nothing changes", async ({ page }) => {
  await openListening(page, { templates: { user: [BROKEN, RAID] } });
  await picker(page).selectOption({ label: "broken (invalid)" });

  const alert = page.getByRole("alert");
  await expect(alert).toHaveText(asRead(BROKEN_REFUSAL));
  await expect(alert).toBeInViewport({ ratio: 1 });
  const body = (await page.locator(".settings-window__body").boundingBox())!;
  expect((await alert.boundingBox())!.y).toBeGreaterThanOrEqual(body.y + body.height - 0.5);
  expect(await picked(page)).toEqual([{ key: "broken.yaml" }]);
  await expect.poll(() => shownTemplate(page)).toBe("Night Shift");
  await expect(smallLabels(page)).toHaveText(["Volume up", "Volume down"]);

  // The next one is asked for with the reason gone, before it is known how it goes.
  await holdAnswers(page, "set_template");
  await picker(page).selectOption({ label: "raid" });
  await expect(alert).toHaveCount(0);
  await letAnswerGo(page, "set_template", 0);
  await expect.poll(() => shownTemplate(page)).toBe("raid");
  await expect(alert).toHaveCount(0);
});

test("a new template is listed when the window comes back to the front", async ({ page }) => {
  await openListening(page, {});
  expect(await listed(page, "My templates")).toEqual(["(none)"]);
  await expect(picker(page).locator("option", { hasText: "(none)" })).toBeDisabled();

  await changeTemplates(page, { user: [RAID] });
  await comeBack(page);
  await expect.poll(() => listed(page, "My templates")).toEqual(["raid"]);
  await expect.poll(() => shownTemplate(page)).toBe("Night Shift");
});

test("a new template is listed when they are reloaded in the tray", async ({ page }) => {
  await openListening(page, { templates: { user: [WORK] } });
  await changeTemplates(page, { user: [RAID, WORK] });
  // `Reload templates` tells the settings, whatever it read.
  await emitSettingsChanged(page, {});
  await expect.poll(() => listed(page, "My templates")).toEqual(["raid", "work"]);
});

test("the template on the panel is shown though it left its folder", async ({ page }) => {
  await openListening(page, { templates: { active: RAID_NAMED, user: [RAID, WORK] } });
  await expect.poll(() => shownTemplate(page)).toBe("raid");

  await changeTemplates(page, { user: [WORK] });
  await comeBack(page);
  await expect.poll(() => listed(page, "My templates")).toEqual(["work"]);
  expect(await shownTemplate(page)).toBe("raid");
  await expect(picker(page).locator("option").first()).toHaveText("raid");
  await expect(picker(page).locator("option").first()).toBeDisabled();

  // With another one on the panel, it is listed no more.
  await picker(page).selectOption({ label: "work" });
  await expect.poll(() => shownTemplate(page)).toBe("work");
  await expect(picker(page).locator("option", { hasText: "raid" })).toHaveCount(0);
});

const waitingLine = (page: Page): Locator => page.locator(".settings-window__waiting");

test("the chosen template that is not on the panel is told, with what it waits for", async ({ page }) => {
  const options: FakeOptions = {
    displays: THREE_DISPLAYS,
    saved: { monitor: TOUCH.id, fullScreen: true },
    templates: { active: RAID_NAMED, user: [RAID, WORK] },
  };
  await openListening(page, options);
  await expect(waitingLine(page)).toHaveCount(0);

  // Its display goes away, and the panel shows one that fits the window.
  await changeTemplates(page, { active: DEFAULT_TEMPLATES.active, waiting: RAID_NAMED });
  await emitDisplaysChanged(page, [WIDE, ABOVE]);
  await expect(waitingLine(page)).toHaveText("raid comes back with its display.");
  await expect(waitingLine(page)).toBeInViewport({ ratio: 1 });
  // Under the picker.
  const [over, under] = [(await picker(page).boundingBox())!, (await waitingLine(page).boundingBox())!];
  expect(under.y).toBeGreaterThanOrEqual(over.y + over.height);
  await expect.poll(() => shownTemplate(page)).toBe("Night Shift");

  // The display is back, but too low for it now.
  await emitDisplaysChanged(page, [WIDE, ABOVE, { ...TOUCH, height: 160 }]);
  await expect(waitingLine(page)).toHaveText("raid is not on the panel: it does not load or fit.");

  // Another one chosen takes its place.
  await picker(page).selectOption({ label: "work" });
  await expect.poll(() => shownTemplate(page)).toBe("work");
  await expect(waitingLine(page)).toHaveCount(0);
});

for (const { name, options, told } of [
  {
    name: "its display is missing",
    options: { displays: THREE_DISPLAYS, saved: { monitor: "\\\\.\\DISPLAY9", fullScreen: true } },
    told: "raid comes back with its display.",
  },
  {
    name: "it does not fit",
    options: { displays: [ON_ITS_SIDE], saved: { monitor: ON_ITS_SIDE.id, fullScreen: true } },
    told: "raid is not on the panel: it does not load or fit.",
  },
] satisfies { name: string; options: FakeOptions; told: string }[]) {
  test(`with a template that waits nothing overflows: ${name}`, async ({ page }) => {
    await giveWindow(page);
    await openListening(page, { ...options, templates: { waiting: RAID_NAMED, user: [RAID] } });
    await expect(waitingLine(page)).toHaveText(told);
    const nothingOverflows = async () => {
      await expectNothingOverflows(page);
      expect(await cutTexts(page)).toEqual([]);
      await expect(page.locator(".panel-miniature")).toBeInViewport({ ratio: 1 });
    };
    await expect(page.getByText(ONLY_FOR_FIXED_KEYS, { exact: true })).toBeVisible();
    await nothingOverflows();

    await choice(page, "Fixed keys").click();
    await expect(page.getByText("The size of every key", { exact: true })).toBeVisible();
    await nothingOverflows();
  });
}

/** Each line of `Key size`, with what makes it. */
const KEY_SIZE_LINES: { line: string; options: FakeOptions; keySize: KeySize }[] = [
  { line: "The size of every key", options: inARow(7), keySize: "large" },
  { line: "Large is too big here", options: inARow(8), keySize: "medium" },
  { line: "Large is too big here. It returns where it fits", options: inARow(8), keySize: "large" },
  { line: "Only Small fits here", options: inARow(9), keySize: "small" },
  { line: "Only Small fits here. Medium returns where it fits", options: inARow(9), keySize: "medium" },
  { line: "Only Small fits here. Large returns where it fits", options: inARow(9), keySize: "large" },
  { line: "This template sets its own key size", options: withItsOwnKeys(7), keySize: "large" },
];

/** The most the columns hold: a template that waits and a display that is missing, with one of those lines. */
const fullColumns = ({ options, keySize }: (typeof KEY_SIZE_LINES)[number]): FakeOptions => ({
  ...options,
  displays: THREE_DISPLAYS,
  saved: { monitor: "\\\\.\\DISPLAY9", fullScreen: true, keySize, layout: "fixed" },
  templates: { waiting: RAID_NAMED, user: [RAID] },
});

for (const full of KEY_SIZE_LINES) {
  const { line } = full;
  test(`with the columns full nothing overflows: ${line}`, async ({ page }) => {
    await giveWindow(page);
    await openListening(page, fullColumns(full));
    await expect(waitingLine(page)).toHaveText("raid comes back with its display.");
    await expect(page.getByText("The panel is a window on the main display until it is back.")).toBeVisible();
    const hint = page.locator("#key-size-hint");
    await expect(hint).toHaveText(line);
    // Two lines of 16px at most.
    expect((await hint.boundingBox())!.height).toBeLessThanOrEqual(32);
    await expectNothingOverflows(page);
    expect(await cutTexts(page)).toEqual([]);
    await expect(page.locator(".panel-miniature")).toBeInViewport({ ratio: 1 });
  });
}

/** Enshrouded in use, with `raid` on the panel; the user's own is `Night Shift`. */
const IN_ENSHROUDED: FakeOptions = {
  ...RAID.shows,
  templates: { active: RAID_NAMED, app: "Enshrouded", waiting: DEFAULT_TEMPLATES.active, user: [BROKEN, RAID, WORK] },
  applications: {
    saved: [{ program: "enshrouded.exe", name: "Enshrouded", template: "raid.yaml" }],
    inUse: "enshrouded.exe",
  },
};

const IN_USE = "Enshrouded is in use. Night Shift comes back when you leave it.";
const LOCKED = "Panel locked: unlock it to change template";

test("the application in use is told, with the template that comes back", async ({ page }) => {
  await giveWindow(page);
  await openListening(page, IN_ENSHROUDED);
  await expect(waitingLine(page)).toHaveText(IN_USE);
  await expect(waitingLine(page)).toBeInViewport({ ratio: 1 });
  expect(await shownTemplate(page)).toBe("raid");
  await expectNothingOverflows(page);
  expect(await cutTexts(page)).toEqual([]);

  await emitInUse(page, null);
  await expect(waitingLine(page)).toHaveCount(0);
  await expect.poll(() => shownTemplate(page)).toBe("Night Shift");

  // Without an application, one picked is the user's own at once.
  await picker(page).selectOption({ label: "work" });
  await expect.poll(() => shownTemplate(page)).toBe("work");
  await expect(waitingLine(page)).toHaveCount(0);
  await emitInUse(page, "enshrouded.exe");
  await expect(waitingLine(page)).toHaveText("Enshrouded is in use. work comes back when you leave it.");
});

test("a template chosen with an application in use waits for the answer on the panel", async ({ page }) => {
  await giveWindow(page);
  await openListening(page, IN_ENSHROUDED);
  await picker(page).selectOption({ label: "work" });
  await expect(waitingLine(page)).toHaveText("Answer on the panel: change to work?");
  await expect(waitingLine(page)).toHaveCount(1);
  await expect(waitingLine(page)).toBeInViewport({ ratio: 1 });
  // The picker goes back to the one on the panel, and can be used.
  await expect.poll(() => shownTemplate(page)).toBe("raid");
  await expect(picker(page)).toBeEnabled();
  await expect(smallLabels(page)).toHaveText(["Ready check"]);
  // It is answered on the panel, not here.
  await expect(page.getByRole("alertdialog")).toHaveCount(0);
  await expect(page.getByRole("alert")).toHaveCount(0);
  await expectNothingOverflows(page);

  // The last one chosen is the one asked about.
  await picker(page).selectOption({ label: "Features" });
  await expect(waitingLine(page)).toHaveText("Answer on the panel: change to Features?");

  await emitAnswered(page, false);
  await expect(waitingLine(page)).toHaveText(IN_USE);
  expect(await shownTemplate(page)).toBe("raid");

  await picker(page).selectOption({ label: "work" });
  await expect(waitingLine(page)).toHaveText("Answer on the panel: change to work?");
  await emitAnswered(page, true);
  await expect.poll(() => shownTemplate(page)).toBe("work");
  await expect(smallLabels(page)).toHaveText(["Mute"]);
  await expect(waitingLine(page)).toHaveText(IN_USE);
  expect(await picked(page)).toEqual([{ key: "work.yaml" }, { key: "builtin:features.yaml" }, { key: "work.yaml" }]);
});

test("with the panel off a template chosen asks nothing, and on again the application has its own", async ({ page }) => {
  await openListening(page, IN_ENSHROUDED);
  await expect(waitingLine(page)).toHaveText(IN_USE);
  const box = page.getByRole("checkbox", { name: "Show the panel on this PC" });
  await box.click();
  await expect(box).not.toBeChecked();

  await picker(page).selectOption({ label: "work" });
  await expect.poll(() => shownTemplate(page)).toBe("work");
  await expect(smallLabels(page)).toHaveText(["Mute"]);
  await expect(waitingLine(page)).toHaveCount(0);

  await box.click();
  await expect(box).toBeChecked();
  await expect.poll(() => shownTemplate(page)).toBe("raid");
  await expect(waitingLine(page)).toHaveText("Enshrouded is in use. work comes back when you leave it.");
});

test("one picked in the tray is told to wait too, and leaving the application takes it away", async ({ page }) => {
  await openListening(page, IN_ENSHROUDED);
  await emitTemplatePicked(page, "work.yaml");
  await expect(waitingLine(page)).toHaveText("Answer on the panel: change to work?");
  await emitInUse(page, null);
  await expect(waitingLine(page)).toHaveCount(0);
  await expect.poll(() => shownTemplate(page)).toBe("Night Shift");
});

test("with an application in use, one that does not load is refused and nothing is asked", async ({ page }) => {
  await openListening(page, IN_ENSHROUDED);
  await picker(page).selectOption({ label: "broken (invalid)" });
  await expect(page.getByRole("alert")).toHaveText(asRead(BROKEN_REFUSAL));
  await expect.poll(() => shownTemplate(page)).toBe("raid");
  await expect(waitingLine(page)).toHaveText(IN_USE);
});

for (const { name, options, own } of [
  { name: "with no application", options: { templates: { user: [RAID] } }, own: "Night Shift" },
  { name: "with an application in use", options: IN_ENSHROUDED, own: "raid" },
] satisfies { name: string; options: FakeOptions; own: string }[]) {
  test(`with the panel locked the templates are greyed and it says why, until it is unlocked: ${name}`, async ({ page }) => {
    await giveWindow(page);
    await openListening(page, options);
    await expect(picker(page)).toBeEnabled();
    const before = await waitingLine(page).allTextContents();

    await emitLocked(page, true);
    await expect(picker(page)).toBeDisabled();
    await expect(waitingLine(page)).toHaveText(LOCKED);
    await expect(waitingLine(page)).toHaveCount(1);
    await expect(waitingLine(page)).toBeInViewport({ ratio: 1 });
    expect(await shownTemplate(page)).toBe(own);
    await expectNothingOverflows(page);
    expect(await cutTexts(page)).toEqual([]);

    await emitLocked(page, false);
    await expect(picker(page)).toBeEnabled();
    await expect.poll(() => waitingLine(page).allTextContents()).toEqual(before);
    expect(await shownTemplate(page)).toBe(own);
    expect(await picked(page)).toEqual([]);
  });
}

test("a panel locked before the window opens has its templates greyed from the start", async ({ page }) => {
  await openListening(page, { locked: true });
  await expect(picker(page)).toBeDisabled();
  await expect(waitingLine(page)).toHaveText(LOCKED);
});

test("one chosen as the lock goes on is refused at the foot", async ({ page }) => {
  await openListening(page, { templates: { user: [RAID] } });
  await holdAnswers(page, "set_template");
  await picker(page).selectOption({ label: "raid" });
  await expect.poll(() => heldAnswers(page, "set_template")).toBe(1);
  await emitLocked(page, true);
  await letAnswerGo(page, "set_template", 0);

  await expect(page.getByRole("alert")).toHaveText("The panel is locked: unlock it to change its template");
  await expect.poll(() => shownTemplate(page)).toBe("Night Shift");
  await expect(picker(page)).toBeDisabled();
  await expect(waitingLine(page)).toHaveText(LOCKED);
  await expect(smallLabels(page)).toHaveText(["Volume up", "Volume down"]);
});

test("a template with a name of 80 letters stays inside the head", async ({ page }) => {
  const [shown, waiting] = ["RAIDS", "CALLS"].map((start) => start + " MAMMOTH WARBAND WOW MAIN".repeat(3));
  expect([shown.length, waiting.length]).toEqual([80, 80]);
  await giveWindow(page);
  await openListening(page, {
    displays: THREE_DISPLAYS,
    templates: {
      active: { key: `${shown}.yaml`, label: shown },
      waiting: { key: `${waiting}.yaml`, label: waiting },
      user: [mine(shown, "Ready check"), mine(waiting, "Mute")],
    },
  });
  expect(await shownTemplate(page)).toBe(shown);
  await expect(waitingLine(page)).toContainText(waiting);

  const head = (await page.locator(".settings-window__head").boundingBox())!;
  expect(head.x + head.width).toBeLessThanOrEqual((await sizeOf(page)).width);
  const [select, line] = [(await picker(page).boundingBox())!, (await waitingLine(page).boundingBox())!];
  for (const [what, box] of [["the picker", select], ["the line", line]] as const) {
    expect(box.x, what).toBeGreaterThanOrEqual(head.x);
    expect(box.x + box.width, what).toBeLessThanOrEqual(head.x + head.width);
    expect(box.y, what).toBeGreaterThanOrEqual(head.y);
    expect(box.y + box.height, what).toBeLessThanOrEqual(head.y + head.height);
    expect(box.width, what).toBeGreaterThan(80);
  }
  // Neither lies over the other.
  const apart = select.x + select.width <= line.x || select.y + select.height <= line.y;
  expect(apart, `${JSON.stringify(select)} and ${JSON.stringify(line)}`).toBe(true);
  await expectNothingOverflows(page);
});

for (const { name, asked } of [
  { name: "the application in use", asked: false },
  { name: "the question", asked: true },
]) {
  test(`with names of 80 letters the line of ${name} stays inside the head`, async ({ page }) => {
    const [program, shown, own] = ["GAMES", "RAIDS", "CALLS"].map((start) => start + " MAMMOTH WARBAND WOW MAIN".repeat(3));
    await giveWindow(page);
    await openListening(page, {
      templates: {
        active: { key: `${shown}.yaml`, label: shown },
        app: program,
        waiting: { key: `${own}.yaml`, label: own },
        user: [mine(shown, "Ready check"), mine(own, "Mute")],
      },
    });
    if (asked) await emitTemplatePicked(page, `${own}.yaml`);
    await expect(waitingLine(page)).toHaveText(
      asked ? `Answer on the panel: change to ${own}?` : `${program} is in use. ${own} comes back when you leave it.`,
    );
    await expect(waitingLine(page)).toBeInViewport({ ratio: 1 });
    await expectNothingOverflows(page);
  });
}

test("a template is chosen with the keyboard, and the focus stays on the picker", async ({ page }) => {
  await openListening(page, { templates: { user: [BROKEN, RAID, WORK] } });
  await page.keyboard.press("Tab");
  await expect(picker(page)).toBeFocused();
  await holdAnswers(page, "set_template");

  // A letter picks the option that starts with it, on every system.
  await page.keyboard.press("r");
  await expect.poll(() => heldAnswers(page, "set_template")).toBe(1);
  // While it is answered, the picker is busy and keeps the focus: it is not disabled.
  await expect(picker(page)).toHaveAttribute("aria-busy", "true");
  await expect(picker(page)).toBeEnabled();
  await expect(picker(page)).toBeFocused();
  await letAnswerGo(page, "set_template", 0);
  await expect.poll(() => shownTemplate(page)).toBe("raid");
  await expect(picker(page)).not.toHaveAttribute("aria-busy", "true");
  await expect(picker(page)).toBeFocused();
  await expect(smallLabels(page)).toHaveText(["Ready check"]);

  // Nor does a refusal take it. The browser takes letters typed within a second as one word.
  await page.waitForTimeout(1_100);
  await page.keyboard.press("b");
  await expect.poll(() => heldAnswers(page, "set_template")).toBe(2);
  await letAnswerGo(page, "set_template", 1);
  await expect(page.getByRole("alert")).toHaveText(asRead(BROKEN_REFUSAL));
  await expect.poll(() => shownTemplate(page)).toBe("raid");
  await expect(picker(page)).toBeFocused();
  expect(await picked(page)).toEqual([{ key: "raid.yaml" }, { key: "broken.yaml" }]);
});

test("while a choice is answered no other one is taken", async ({ page }) => {
  await openListening(page, { templates: { user: [RAID, WORK] } });
  await holdAnswers(page, "set_template");
  await picker(page).selectOption({ label: "raid" });
  await expect(picker(page)).toHaveAttribute("aria-busy", "true");
  await picker(page).selectOption({ label: "work" });
  await page.waitForTimeout(200);
  expect(await picked(page)).toEqual([{ key: "raid.yaml" }]);

  await letAnswerGo(page, "set_template", 0);
  await expect(picker(page)).not.toHaveAttribute("aria-busy", "true");
  await expect.poll(() => shownTemplate(page)).toBe("raid");
  await expect(smallLabels(page)).toHaveText(["Ready check"]);

  // Then it takes another.
  await picker(page).selectOption({ label: "work" });
  await expect.poll(() => heldAnswers(page, "set_template")).toBe(2);
  await letAnswerGo(page, "set_template", 1);
  await expect.poll(() => shownTemplate(page)).toBe("work");
});

test("of two lists that cross, the last one asked for is shown", async ({ page }) => {
  await openListening(page, { templates: { user: [RAID, WORK] } });
  await holdAnswers(page, "list_templates");
  await emitTemplatePicked(page, "raid.yaml");
  await expect.poll(() => heldAnswers(page, "list_templates")).toBeGreaterThan(0);
  const older = await heldAnswers(page, "list_templates");
  await emitTemplatePicked(page, "work.yaml");
  await expect.poll(() => heldAnswers(page, "list_templates")).toBeGreaterThan(older);
  const all = await heldAnswers(page, "list_templates");
  expect(await shownTemplate(page)).toBe("Night Shift");

  for (let index = older; index < all; index += 1) await letAnswerGo(page, "list_templates", index);
  await expect.poll(() => shownTemplate(page)).toBe("work");
  // The older answers come late.
  for (let index = 0; index < older; index += 1) await letAnswerGo(page, "list_templates", index);
  await page.waitForTimeout(200);
  expect(await shownTemplate(page)).toBe("work");
});

// --- The menu, and the applications with a template of their own ---

/** The view of the applications. */
const applications = (page: Page): Locator => page.getByRole("region", { name: "Applications", exact: true });

/** The applications with a template, one each. */
const rows = (page: Page): Locator =>
  applications(page).getByRole("list", { name: "Applications with a template", exact: true }).getByRole("listitem");

const templateFor = (page: Page, name: string): Locator =>
  applications(page).getByRole("combobox", { name: `Template for ${name}`, exact: true });

const removeButton = (page: Page, name: string): Locator =>
  applications(page).getByRole("button", { name: `Remove ${name}`, exact: true });

const addButton = (page: Page): Locator =>
  applications(page).getByRole("button", { name: "Add application…", exact: true });

/** What `Add application…` opens. */
const adding = (page: Page): Locator => applications(page).getByRole("group", { name: "Add an application", exact: true });

/** The button of a program that is open. */
const openOne = (page: Page, { name, title, program }: OpenApplication): Locator =>
  adding(page).getByRole("button", { name: `${name}, ${title}, ${program}`, exact: true });

const chooseFile = (page: Page): Locator => adding(page).getByRole("button", { name: "Choose a file…", exact: true });

const EMPTY = "Pick a template for a game or an application, and it comes up when you are using it.";

/** What a `select` shows: the text of its chosen option. */
const shownIn = (select: Locator): Promise<string | undefined> =>
  select.evaluate((element: HTMLSelectElement) => element.selectedOptions[0]?.text);

/** Every change of the applications the window asked for, in order. */
const asked = async (page: Page): Promise<FakeCall[]> =>
  (await calls(page)).filter(({ cmd }) => cmd === "set_application" || cmd === "remove_application");

/** How many times the window asked for `cmd`. */
const timesAsked = async (page: Page, cmd: string): Promise<number> =>
  (await calls(page)).filter((call) => call.cmd === cmd).length;

const ENSHROUDED: OpenApplication = { program: "enshrouded.exe", name: "Enshrouded", title: "Enshrouded - Flameborn" };
const NOTEPAD: OpenApplication = { program: "notepad.exe", name: "Notepad", title: "notes.txt - Notepad" };
const PAINT: OpenApplication = { program: "mspaint.exe", name: "Paint", title: "Untitled - Paint" };

/** `application` in the list, with the template `template`. */
const saved = ({ program, name }: OpenApplication, template: string): FakeApplication => ({ program, name, template });

const THREE = [saved(ENSHROUDED, "raid.yaml"), saved(NOTEPAD, "work.yaml"), saved(PAINT, "builtin:features.yaml")];

/** Opens Plinth settings on the applications, with the templates of the user `RAID` and `WORK` unless `options` says others. */
async function openApplicationsView(page: Page, options: FakeOptions = {}): Promise<void> {
  await openSettings(page, { templates: { user: [RAID, WORK] }, ...options });
  await section(page, "Applications").click();
  await expect(applications(page)).toBeVisible();
}

/** Until the list has the applications `names`, in this order, each with its template. */
async function expectApplications(page: Page, expected: Record<string, string>): Promise<void> {
  const names = Object.keys(expected);
  await expect(rows(page)).toHaveCount(names.length);
  for (const [index, name] of names.entries()) {
    const select = rows(page).nth(index).getByRole("combobox", { name: `Template for ${name}`, exact: true });
    await expect.poll(() => shownIn(select), name).toBe(expected[name]);
  }
}

/** What scrolls in the window, by its class: the page, the window and whatever in it can, when its content does not fit. */
const scrolling = (page: Page): Promise<{ what: string; down: number; across: number }[]> =>
  page.evaluate(() => {
    const whole = [document.documentElement, document.querySelector("main.settings-window")!];
    const inside = [...whole[1].querySelectorAll(":not(select, select *)")].filter((element) => {
      const { overflowX, overflowY } = getComputedStyle(element);
      return [overflowX, overflowY].some((overflow) => overflow === "auto" || overflow === "scroll");
    });
    return [...whole, ...inside]
      .map((element) => ({
        what: element.className || element.tagName,
        down: element.scrollHeight - element.clientHeight,
        across: element.scrollWidth - element.clientWidth,
      }))
      .filter(({ down, across }) => down > 0 || across > 0);
  });

/** What the row of an application without a template says. */
const CHOOSE = "Choose a template to add it";

const backButton = (page: Page): Locator => applications(page).getByRole("button", { name: "Back", exact: true });

/** The background of `row`, and whether it has a stripe of the accent at its left, however it is drawn. */
const lookOf = (row: Locator): Promise<{ background: string; stripe: boolean }> =>
  row.evaluate((element, accent) => {
    const own = getComputedStyle(element);
    const drawn = [own, getComputedStyle(element, "::before"), getComputedStyle(element, "::after")];
    const border = drawn.some((style) => parseFloat(style.borderLeftWidth) > 0 && style.borderLeftColor === accent);
    const filled = drawn.slice(1).some((style) => style.content !== "none" && style.backgroundColor === accent);
    return { background: own.backgroundColor, stripe: border || filled || own.boxShadow.includes(accent) };
  }, "rgb(224, 176, 92)");

/** The last row is that of `name`, which has no template yet: it stands out, and is chosen one or left with Back. */
async function expectWaiting(page: Page, name: string): Promise<void> {
  const row = rows(page).last();
  const select = row.getByRole("combobox", { name: `Template for ${name}`, exact: true });
  await expect(select).toBeFocused();
  await expect(select).toHaveValue("");
  await expect(row).toHaveAttribute("data-pending");
  await expect(row.getByText(CHOOSE, { exact: true })).toBeVisible();
  await expect(select).toHaveAccessibleDescription(CHOOSE);
  await expect(row.getByRole("button")).toHaveText(["Back"]);
  await expect(backButton(page)).toHaveCount(1);
  await expect(addButton(page)).toHaveCount(0);
  await expect(adding(page)).toHaveCount(0);
  const look = await lookOf(row);
  expect(look.stripe, "a stripe of the accent").toBe(true);
  expect(look.background, "a background of its own").not.toBe("rgba(0, 0, 0, 0)");
}

/** The last row is that of `name`, just given its template: one more, with the focus still there. */
async function expectAdded(page: Page, name: string): Promise<void> {
  const row = rows(page).last();
  await expect(templateFor(page, name)).toBeFocused();
  await expect(templateFor(page, name)).toHaveAccessibleDescription("");
  await expect(row).not.toHaveAttribute("data-pending");
  await expect(row.getByText(CHOOSE)).toHaveCount(0);
  await expect(row.getByRole("button", { name: `Remove ${name}`, exact: true })).toBeVisible();
  await expect(backButton(page)).toHaveCount(0);
  await expect(addButton(page)).toBeVisible();
  expect(await lookOf(row)).toEqual({ background: "rgba(0, 0, 0, 0)", stripe: false });
}

/** Brings each control of the applications into the window, and fails if one cannot be whole in it. */
async function expectEveryControlReached(page: Page, count: number): Promise<void> {
  const controls = applications(page).locator("button, select");
  await expect(controls).toHaveCount(count);
  for (let index = 0; index < count; index += 1) {
    await controls.nth(index).scrollIntoViewIfNeeded();
    await expect(controls.nth(index)).toBeInViewport({ ratio: 1 });
  }
}

test("the window opens on the panel, and the menu goes to the applications and back", async ({ page }) => {
  await openSettings(page);
  // The templates have their section between the panel and the buttons now.
  await expect(menu(page).getByRole("button")).toHaveText(["Panel", "Templates", "Buttons", "Applications", "Plugins"]);
  const where = page.getByRole("group", { name: "Where the panel goes" });
  const expectSection = async (current: "Panel" | "Applications", other: "Panel" | "Applications") => {
    await expect(section(page, current)).toHaveAttribute("aria-current", "page");
    await expect(section(page, other)).not.toHaveAttribute("aria-current", "page");
    await expect(where).toHaveCount(current === "Panel" ? 1 : 0);
    await expect(applications(page)).toHaveCount(current === "Applications" ? 1 : 0);
    // The template is over both.
    await expect(picker(page)).toBeVisible();
  };
  await expectSection("Panel", "Applications");

  await section(page, "Applications").click();
  await expectSection("Applications", "Panel");
  await section(page, "Panel").click();
  await expectSection("Panel", "Applications");
  await expect(miniature(page)).toBeVisible();

  // It opens on the panel every time, whatever was shown last.
  await section(page, "Applications").click();
  await expectSection("Applications", "Panel");
  await page.reload();
  await expect(menu(page)).toBeVisible();
  await expectSection("Panel", "Applications");
});

test("the menu has no applications until Plinth says it follows them", async ({ page }) => {
  await installFakeBackend(page, { hold: ["list_applications"] });
  await page.goto("/#settings");
  await expect(miniature(page)).toBeVisible();
  await expect.poll(() => heldAnswers(page, "list_applications")).toBeGreaterThan(0);
  // The templates have their section between the panel and the buttons now.
  await expect(menu(page).getByRole("button")).toHaveText(["Panel", "Templates", "Buttons", "Plugins"]);

  const count = await heldAnswers(page, "list_applications");
  for (let index = 0; index < count; index += 1) await letAnswerGo(page, "list_applications", index);
  await expect(section(page, "Applications")).toBeVisible();
  await expect(section(page, "Panel")).toHaveAttribute("aria-current", "page");
});

test("where the applications are not followed the menu has the other sections", async ({ page }) => {
  await openListening(page, { applications: { supported: false } });
  await expect.poll(() => timesAsked(page, "list_applications")).toBeGreaterThan(0);
  // Read again, it says the same.
  await emitSettingsChanged(page, {});
  await comeBack(page);
  await page.waitForTimeout(200);
  // The templates have their section between the panel and the buttons now.
  await expect(page.getByRole("button")).toHaveText(["Panel", "Templates", "Buttons", "Plugins"]);
});

test("with no application a line says what they are for", async ({ page }) => {
  await openApplicationsView(page);
  await expect(applications(page).getByText(EMPTY, { exact: true })).toBeVisible();
  await expect(applications(page).getByRole("list")).toHaveCount(0);
  await expect(addButton(page)).toBeEnabled();
  expect(await scrolling(page)).toEqual([]);
  expect(await cutTexts(page)).toEqual([]);
});

test("each application is there with its name, its program and its template", async ({ page }) => {
  await openApplicationsView(page, { applications: { saved: THREE } });
  await expectApplications(page, { Enshrouded: "raid", Notepad: "work", Paint: "Features" });
  for (const [index, { name, program }] of THREE.entries()) {
    const row = rows(page).nth(index);
    await expect(row.getByText(name, { exact: true })).toBeVisible();
    await expect(row.getByText(program, { exact: true })).toBeVisible();
    await expect(row.getByRole("button", { name: `Remove ${name}`, exact: true })).toBeVisible();
    await expect(templateFor(page, name)).toHaveAccessibleDescription("");
  }
  await expect(applications(page).getByText(EMPTY)).toHaveCount(0);
  // The same templates as over the settings, in the same groups.
  const groups = (select: Locator) =>
    select.locator("optgroup").evaluateAll((all) =>
      all.map((group) => [(group as HTMLOptGroupElement).label, ...[...group.children].map((one) => one.textContent)]),
    );
  expect(await groups(templateFor(page, "Notepad"))).toEqual([
    ["Built-in", "Night Shift", "Features"],
    ["My templates", "raid", "work"],
  ]);
  await expect(templateFor(page, "Notepad")).toHaveCSS("color-scheme", "dark");
  expect(await scrolling(page)).toEqual([]);
  expect(await cutTexts(page)).toEqual([]);
  // Shown, not changed.
  expect(await asked(page)).toEqual([]);
});

test("another template for an application is saved at once, and the panel keeps its own", async ({ page }) => {
  await openApplicationsView(page, { applications: { saved: THREE } });
  await templateFor(page, "Notepad").selectOption({ label: "raid" });
  // The template of another one too: one serves several.
  await expectApplications(page, { Enshrouded: "raid", Notepad: "raid", Paint: "Features" });
  expect(await asked(page)).toEqual([
    { cmd: "set_application", args: { program: "notepad.exe", name: "Notepad", template: "raid.yaml" } },
  ]);
  // It is not the one in use.
  expect(await shownTemplate(page)).toBe("Night Shift");
  await expect(page.getByRole("alert")).toHaveCount(0);
});

test("the panel changes at once with the application in use, and nothing is asked", async ({ page }) => {
  await openApplicationsView(page, { applications: { open: [ENSHROUDED], inUse: "enshrouded.exe" } });
  await addButton(page).click();
  await openOne(page, ENSHROUDED).click();
  await templateFor(page, "Enshrouded").selectOption({ label: "raid" });
  await expect.poll(() => shownTemplate(page)).toBe("raid");
  await expect(page.getByRole("alertdialog")).toHaveCount(0);
  await section(page, "Panel").click();
  await expect(smallLabels(page)).toHaveText(["Ready check"]);

  await section(page, "Applications").click();
  await templateFor(page, "Enshrouded").selectOption({ label: "work" });
  await expect.poll(() => shownTemplate(page)).toBe("work");

  // Without it, the one the user chose is back.
  await removeButton(page, "Enshrouded").click();
  await expect.poll(() => shownTemplate(page)).toBe("Night Shift");
  await section(page, "Panel").click();
  await expect(smallLabels(page)).toHaveText(["Volume up", "Volume down"]);
  expect(await picked(page)).toEqual([]);
});

test("with the panel locked the applications can still be changed, and the panel gets it unlocked", async ({ page }) => {
  await openApplicationsView(page, IN_ENSHROUDED);
  await emitLocked(page, true);
  await expect(picker(page)).toBeDisabled();
  await expect(templateFor(page, "Enshrouded")).toBeEnabled();
  await expect(addButton(page)).toBeEnabled();

  await templateFor(page, "Enshrouded").selectOption({ label: "work" });
  await expectApplications(page, { Enshrouded: "work" });
  await expect(page.getByRole("alert")).toHaveCount(0);
  expect(await shownTemplate(page)).toBe("raid");
  await expect(waitingLine(page)).toHaveText(LOCKED);

  await emitLocked(page, false);
  await expect.poll(() => shownTemplate(page)).toBe("work");
  await expect(picker(page)).toBeEnabled();
  await expect(waitingLine(page)).toHaveText(IN_USE);
});

test("an open program is added at the end, and nothing is saved until it has a template", async ({ page }) => {
  await openApplicationsView(page, {
    applications: { saved: [saved(NOTEPAD, "work.yaml")], open: [ENSHROUDED, NOTEPAD, PAINT] },
  });
  await addButton(page).click();
  // Without the one in the list.
  await expect(openOne(page, ENSHROUDED)).toBeFocused();
  await expect(openOne(page, PAINT)).toBeVisible();
  await expect(openOne(page, NOTEPAD)).toHaveCount(0);
  await expect(adding(page).getByRole("button")).toHaveCount(4);
  await expect(chooseFile(page)).toBeVisible();
  await expect(
    adding(page).getByText("Started from a launcher? Open the game first and pick it here, not the launcher.", {
      exact: true,
    }),
  ).toBeVisible();
  await expect(adding(page).getByText("No other application is open.")).toHaveCount(0);
  expect(await scrolling(page)).toEqual([]);
  expect(await cutTexts(page)).toEqual([]);

  await openOne(page, ENSHROUDED).click();
  await expect(adding(page)).toHaveCount(0);
  await expectApplications(page, { Notepad: "work", Enshrouded: "Choose a template…" });
  const select = templateFor(page, "Enshrouded");
  await expect(select).toBeFocused();
  await expect(select).toHaveValue("");
  await expect(select.locator("option", { hasText: "Choose a template…" })).toBeDisabled();
  await expect(rows(page).last().getByText("enshrouded.exe", { exact: true })).toBeVisible();

  // It waits for its template, whatever is read meanwhile.
  const before = await timesAsked(page, "list_applications");
  await comeBack(page);
  await expect.poll(() => timesAsked(page, "list_applications")).toBeGreaterThan(before);
  await page.waitForTimeout(200);
  await expectApplications(page, { Notepad: "work", Enshrouded: "Choose a template…" });
  expect(await asked(page)).toEqual([]);

  await select.selectOption({ label: "raid" });
  await expectApplications(page, { Notepad: "work", Enshrouded: "raid" });
  expect(await asked(page)).toEqual([
    { cmd: "set_application", args: { program: "enshrouded.exe", name: "Enshrouded", template: "raid.yaml" } },
  ]);
  await expect(select.locator("option", { hasText: "Choose a template…" })).toHaveCount(0);
  await expectAdded(page, "Enshrouded");

  // It is offered no more.
  await addButton(page).click();
  await expect(openOne(page, PAINT)).toBeFocused();
  await expect(openOne(page, ENSHROUDED)).toHaveCount(0);
});

test("Back from an application without a template goes to the programs that are open, with nothing sent", async ({
  page,
}) => {
  await openApplicationsView(page, { applications: { open: [ENSHROUDED, PAINT] } });
  await addButton(page).click();
  await openOne(page, PAINT).click();
  await expectWaiting(page, "Paint");

  // Read again: another one is open by now, and it is the first.
  await changeApplications(page, { open: [NOTEPAD, ENSHROUDED, PAINT] });
  await backButton(page).click();
  await expect(rows(page)).toHaveCount(0);
  await expect(openOne(page, NOTEPAD)).toBeFocused();
  await expect(openOne(page, PAINT)).toBeVisible();
  await expect(adding(page).getByRole("button")).toHaveCount(5);

  await adding(page).getByRole("button", { name: "Cancel", exact: true }).click();
  await expect(adding(page)).toHaveCount(0);
  await expect(addButton(page)).toBeFocused();
  await expect(applications(page).getByText(EMPTY, { exact: true })).toBeVisible();
  expect(await asked(page)).toEqual([]);
});

test("Back from an application keeps those in the list, and another one can be picked", async ({ page }) => {
  await openApplicationsView(page, {
    applications: { saved: [saved(NOTEPAD, "work.yaml")], open: [ENSHROUDED, NOTEPAD, PAINT] },
  });
  await addButton(page).click();
  await openOne(page, PAINT).click();
  await expectWaiting(page, "Paint");
  await backButton(page).click();
  await expect(openOne(page, ENSHROUDED)).toBeFocused();
  await expectApplications(page, { Notepad: "work" });

  await openOne(page, ENSHROUDED).click();
  await expectWaiting(page, "Enshrouded");
  await expectApplications(page, { Notepad: "work", Enshrouded: "Choose a template…" });
  await templateFor(page, "Enshrouded").selectOption({ label: "raid" });
  await expectApplications(page, { Notepad: "work", Enshrouded: "raid" });
  await expectAdded(page, "Enshrouded");
  expect(await asked(page)).toEqual([
    { cmd: "set_application", args: { program: "enshrouded.exe", name: "Enshrouded", template: "raid.yaml" } },
  ]);
});

test("an application picked by its file waits for its template too, and Back goes to the list", async ({ page }) => {
  await openApplicationsView(page, { applications: { open: [PAINT], file: { ...ENSHROUDED, title: "" } } });
  await addButton(page).click();
  await chooseFile(page).click();
  await expectWaiting(page, "Enshrouded");
  await backButton(page).click();
  await expect(openOne(page, PAINT)).toBeFocused();
  await expect(rows(page)).toHaveCount(0);
  expect(await asked(page)).toEqual([]);

  await chooseFile(page).click();
  await expectWaiting(page, "Enshrouded");
  await templateFor(page, "Enshrouded").selectOption({ label: "work" });
  await expectApplications(page, { Enshrouded: "work" });
  await expectAdded(page, "Enshrouded");
});

test("an application without a template goes back and is picked again with the keyboard", async ({ page }) => {
  await openApplicationsView(page, { applications: { open: [ENSHROUDED] } });
  await addButton(page).focus();
  await page.keyboard.press("Enter");
  await expect(openOne(page, ENSHROUDED)).toBeFocused();
  await page.keyboard.press("Enter");
  await expect(templateFor(page, "Enshrouded")).toBeFocused();
  await page.keyboard.press("Tab");
  await expect(backButton(page)).toBeFocused();
  await page.keyboard.press("Enter");
  await expect(openOne(page, ENSHROUDED)).toBeFocused();
  await expect(rows(page)).toHaveCount(0);

  await page.keyboard.press("Enter");
  await expect(templateFor(page, "Enshrouded")).toBeFocused();
  await page.keyboard.press("r");
  await expectApplications(page, { Enshrouded: "raid" });
  await expectAdded(page, "Enshrouded");
  // After it comes what removes it, and then what adds another.
  await page.keyboard.press("Tab");
  await expect(removeButton(page, "Enshrouded")).toBeFocused();
  await page.keyboard.press("Tab");
  await expect(addButton(page)).toBeFocused();
});

test("an application added elsewhere while it waited here is one of the others", async ({ page }) => {
  await openApplicationsView(page, { applications: { open: [ENSHROUDED] } });
  await addButton(page).click();
  await openOne(page, ENSHROUDED).click();
  await expectWaiting(page, "Enshrouded");
  await changeApplications(page, { saved: [saved(ENSHROUDED, "work.yaml")] });
  await comeBack(page);
  await expectApplications(page, { Enshrouded: "work" });
  await expectAdded(page, "Enshrouded");
  expect(await asked(page)).toEqual([]);
});

for (const size of [
  { width: 1040, height: 660 },
  { width: 600, height: 400 },
]) {
  test(`an application without a template fits in a window of ${size.width} × ${size.height}`, async ({ page }) => {
    await page.setViewportSize(size);
    const calculator = { program: "calc.exe", name: "Calculator", title: "Calculator" };
    await openApplicationsView(page, { applications: { saved: THREE, open: [calculator] } });
    await addButton(page).click();
    await openOne(page, calculator).click();
    await expectWaiting(page, "Calculator");
    await expect(templateFor(page, "Calculator")).toBeInViewport({ ratio: 1 });
    const scrolls = await scrolling(page);
    expect(scrolls.filter(({ across }) => across > 0)).toEqual([]);
    expect(scrolls.map(({ what }) => what).filter((what) => ["HTML", "settings-window"].includes(what))).toEqual([]);
    if (size.height === 660) {
      expect(scrolls).toEqual([]);
      expect(await cutTexts(page)).toEqual([]);
    }
    // Four templates, what removes three of them, and Back.
    await expectEveryControlReached(page, 8);
    const line = rows(page).last().getByText(CHOOSE, { exact: true });
    await line.scrollIntoViewIfNeeded();
    await expect(line).toBeInViewport({ ratio: 1 });
  });
}

test("Cancel closes what was open to add one, with nothing added", async ({ page }) => {
  await openApplicationsView(page, { applications: { open: [ENSHROUDED] } });
  await addButton(page).click();
  await expect(openOne(page, ENSHROUDED)).toBeFocused();
  await adding(page).getByRole("button", { name: "Cancel", exact: true }).click();
  await expect(adding(page)).toHaveCount(0);
  await expect(addButton(page)).toBeFocused();
  await expect(rows(page)).toHaveCount(0);
  expect(await asked(page)).toEqual([]);
});

test("a program that is not open is picked by its file", async ({ page }) => {
  await openApplicationsView(page);
  await addButton(page).click();
  await expect(adding(page).getByText("No other application is open.", { exact: true })).toBeVisible();
  await expect(chooseFile(page)).toBeFocused();

  // The dialog closed without a file: nothing happens.
  await chooseFile(page).click();
  await expect.poll(() => timesAsked(page, "choose_application_file")).toBe(1);
  await page.waitForTimeout(200);
  await expect(adding(page)).toBeVisible();
  await expect(rows(page)).toHaveCount(0);
  await expect(page.getByRole("alert")).toHaveCount(0);

  await changeApplications(page, { file: { ...ENSHROUDED, title: "" } });
  await chooseFile(page).click();
  await expect(adding(page)).toHaveCount(0);
  await expectApplications(page, { Enshrouded: "Choose a template…" });
  await expect(templateFor(page, "Enshrouded")).toBeFocused();
  expect(await asked(page)).toEqual([]);
  await templateFor(page, "Enshrouded").selectOption({ label: "work" });
  await expectApplications(page, { Enshrouded: "work" });
  expect(await asked(page)).toEqual([
    { cmd: "set_application", args: { program: "enshrouded.exe", name: "Enshrouded", template: "work.yaml" } },
  ]);
});

/** Until the foot of the window says `why`, under everything. */
async function expectRefusal(page: Page, why: string): Promise<void> {
  const alert = page.getByRole("alert");
  await expect(alert).toHaveText(why);
  await expect(alert).toBeInViewport({ ratio: 1 });
  const [foot, view] = [(await alert.boundingBox())!, (await applications(page).boundingBox())!];
  expect(foot.y).toBeGreaterThanOrEqual(view.y + view.height - 0.5);
  expect(foot.y + foot.height).toBeCloseTo(660, 0);
}

test("a file that is in the list already is told at the foot, and not repeated", async ({ page }) => {
  await openApplicationsView(page, {
    applications: { saved: [saved(ENSHROUDED, "raid.yaml")], file: { ...ENSHROUDED, name: "Enshrouded Client", title: "" } },
  });
  await addButton(page).click();
  await chooseFile(page).click();
  await expectRefusal(page, "Enshrouded is already in the list");
  await expectApplications(page, { Enshrouded: "raid" });
  await expect(adding(page)).toBeVisible();
  expect(await asked(page)).toEqual([]);
});

const NOT_SAVED = "applications.json could not be written: access is denied";

test("a refused change of the applications is told at the foot, and everything stays", async ({ page }) => {
  await openApplicationsView(page, {
    applications: { saved: THREE, open: [{ program: "calc.exe", name: "Calculator", title: "Calculator" }], refuse: NOT_SAVED },
  });
  const alert = page.getByRole("alert");
  const asBefore = { Enshrouded: "raid", Notepad: "work", Paint: "Features" };
  await templateFor(page, "Notepad").selectOption({ label: "raid" });
  await expectRefusal(page, NOT_SAVED);
  await expectApplications(page, asBefore);

  await removeButton(page, "Enshrouded").click();
  await expect.poll(() => timesAsked(page, "remove_application")).toBe(1);
  await expectRefusal(page, NOT_SAVED);
  await expectApplications(page, asBefore);

  // One being added still waits for its template.
  await addButton(page).click();
  await adding(page).getByRole("button", { name: "Calculator, Calculator, calc.exe", exact: true }).click();
  await templateFor(page, "Calculator").selectOption({ label: "work" });
  await expect.poll(() => timesAsked(page, "set_application")).toBe(2);
  await expectRefusal(page, NOT_SAVED);
  await expectApplications(page, { ...asBefore, Calculator: "Choose a template…" });
  await expectWaiting(page, "Calculator");

  // One that is taken clears the reason.
  await changeApplications(page, { refuse: undefined });
  await templateFor(page, "Calculator").selectOption({ label: "work" });
  await expectApplications(page, { ...asBefore, Calculator: "work" });
  await expect(alert).toHaveCount(0);
});

test("removing one leaves the focus on the one that takes its place", async ({ page }) => {
  await openApplicationsView(page, { applications: { saved: THREE } });
  await removeButton(page, "Notepad").click();
  await expectApplications(page, { Enshrouded: "raid", Paint: "Features" });
  await expect(removeButton(page, "Paint")).toBeFocused();
  // After the last one there is none: the one before it.
  await page.keyboard.press("Enter");
  await expectApplications(page, { Enshrouded: "raid" });
  await expect(removeButton(page, "Enshrouded")).toBeFocused();
  await page.keyboard.press("Enter");
  await expect(applications(page).getByText(EMPTY, { exact: true })).toBeVisible();
  await expect(addButton(page)).toBeFocused();
  expect(await asked(page)).toEqual(
    ["notepad.exe", "mspaint.exe", "enshrouded.exe"].map((program) => ({ cmd: "remove_application", args: { program } })),
  );
});

test("an application is added, changed and removed with the keyboard", async ({ page }) => {
  await openSettings(page, { templates: { user: [RAID, WORK] }, applications: { open: [ENSHROUDED] } });
  const stops = [picker(page), section(page, "Panel"), section(page, "Templates"), section(page, "Buttons"), section(page, "Applications")];
  for (const stop of stops) {
    await page.keyboard.press("Tab");
    await expect(stop).toBeFocused();
  }
  await page.keyboard.press("Enter");
  await expect(applications(page)).toBeVisible();
  // The menu keeps the focus: what follows it is its last entry, and then the section.
  await expect(section(page, "Applications")).toBeFocused();
  await page.keyboard.press("Tab");
  await expect(section(page, "Plugins")).toBeFocused();
  await page.keyboard.press("Tab");
  await expect(addButton(page)).toBeFocused();
  await page.keyboard.press("Enter");
  await expect(openOne(page, ENSHROUDED)).toBeFocused();
  await page.keyboard.press("Enter");
  await expect(templateFor(page, "Enshrouded")).toBeFocused();

  // A letter picks the option that starts with it, on every system.
  await page.keyboard.press("r");
  await expectApplications(page, { Enshrouded: "raid" });
  await expect(templateFor(page, "Enshrouded")).toBeFocused();
  // The browser takes letters typed within a second as one word.
  await page.waitForTimeout(1_100);
  await page.keyboard.press("w");
  await expectApplications(page, { Enshrouded: "work" });
  await expect(templateFor(page, "Enshrouded")).toBeFocused();

  await page.keyboard.press("Tab");
  await expect(removeButton(page, "Enshrouded")).toBeFocused();
  await page.keyboard.press("Enter");
  await expect(rows(page)).toHaveCount(0);
  await expect(addButton(page)).toBeFocused();
  const change = { program: "enshrouded.exe", name: "Enshrouded" };
  expect(await asked(page)).toEqual([
    { cmd: "set_application", args: { ...change, template: "raid.yaml" } },
    { cmd: "set_application", args: { ...change, template: "work.yaml" } },
    { cmd: "remove_application", args: { program: "enshrouded.exe" } },
  ]);
});

test("why the template of an application is not on the panel is read under it", async ({ page }) => {
  await openApplicationsView(page, {
    templates: { user: [BROKEN, RAID] },
    applications: { saved: [saved(ENSHROUDED, "broken.yaml"), saved(NOTEPAD, "old.yaml"), saved(PAINT, "raid.yaml")] },
  });
  await expectApplications(page, { Enshrouded: "broken (invalid)", Notepad: "old", Paint: "raid" });
  for (const [index, name, why] of [
    [0, "Enshrouded", "components a and b share a cell on page main"],
    [1, "Notepad", "old is no longer in its folder"],
  ] as const) {
    await expect(templateFor(page, name)).toHaveAccessibleDescription(why);
    const row = rows(page).nth(index);
    const [reason, called] = [row.getByText(why, { exact: true }), row.getByText(name, { exact: true })];
    await expect(reason).toBeInViewport({ ratio: 1 });
    const [under, over] = [(await reason.boundingBox())!, (await called.boundingBox())!];
    expect(under.y).toBeGreaterThanOrEqual(over.y + over.height);
  }
  await expect(templateFor(page, "Paint")).toHaveAccessibleDescription("");
  // The one that left its folder is shown, and cannot be chosen again.
  const gone = templateFor(page, "Notepad").locator("option", { hasText: "old" });
  await expect(gone).toHaveCount(1);
  await expect(gone).toBeDisabled();
  // It is no refusal of a change.
  await expect(page.getByRole("alert")).toHaveCount(0);
  expect(await scrolling(page)).toEqual([]);
  expect(await cutTexts(page)).toEqual([]);

  // Another one takes its place, and its reason goes.
  await templateFor(page, "Notepad").selectOption({ label: "raid" });
  await expectApplications(page, { Enshrouded: "broken (invalid)", Notepad: "raid", Paint: "raid" });
  await expect(templateFor(page, "Notepad")).toHaveAccessibleDescription("");
  await expect(gone).toHaveCount(0);
});

/** One that does not load for its file, as Rust says it to a Plinth in Spanish. */
const BROKEN_IN_SPANISH: FakeTemplate = {
  key: "broken.yaml",
  label: "broken (no válida)",
  refuse: { message: "falta `id` en `/pages/0`", original: "missing `id`" },
};

test("in Spanish the original in English goes after the reason, at the foot and in the applications", async ({ page }) => {
  await installFakeBackend(page, {
    language: { offered: TEN_LANGUAGES, chosen: "es" },
    templates: { user: [BROKEN_IN_SPANISH, RAID] },
    applications: { saved: [saved(ENSHROUDED, "broken.yaml")] },
  });
  await page.goto("/?lang=es#settings");
  await page.getByRole("combobox", { name: "Plantilla", exact: true }).selectOption({ label: "broken (no válida)" });
  const foot = page.getByRole("alert");
  await expect(foot).toHaveText("broken no se cargó: falta id en /pages/0 (missing id)");
  await expect(foot).toBeInViewport({ ratio: 1 });

  await page.getByRole("button", { name: "Aplicaciones", exact: true }).click();
  const select = page.getByRole("combobox", { name: "Plantilla para Enshrouded", exact: true });
  await expect(select).toHaveAccessibleDescription("falta id en /pages/0 (missing id)");
  await expect(foot).toHaveCount(0);
  expect(await cutTexts(page)).toEqual([]);
});

test("a file of applications that is not valid is told, and none is added until it is mended", async ({ page }) => {
  const why = "applications.json: expected `,` or `]` at line 3 column 5";
  const said = asRead(why);
  await openApplicationsView(page, { applications: { error: why, saved: THREE } });
  await expect(applications(page).getByText(said, { exact: true })).toBeInViewport({ ratio: 1 });
  await expect(addButton(page)).toBeDisabled();
  await expect(rows(page)).toHaveCount(0);

  await changeApplications(page, { error: null });
  await comeBack(page);
  await expectApplications(page, { Enshrouded: "raid", Notepad: "work", Paint: "Features" });
  await expect(applications(page).getByText(said)).toHaveCount(0);
  await expect(addButton(page)).toBeEnabled();
});

for (const [when, tell] of [
  ["the panel changes", (page: Page) => emitPanelChanged(page)],
  ["the settings change", (page: Page) => emitSettingsChanged(page, {})],
  ["the window comes back to the front", comeBack],
] as const) {
  test(`the applications, and those that are open, are read again when ${when}`, async ({ page }) => {
    await openApplicationsView(page, { applications: { saved: [saved(NOTEPAD, "work.yaml")], open: [NOTEPAD, PAINT] } });
    await addButton(page).click();
    await expect(openOne(page, PAINT)).toBeVisible();
    await expect(openOne(page, ENSHROUDED)).toHaveCount(0);

    await changeApplications(page, {
      saved: [saved(NOTEPAD, "raid.yaml"), saved(PAINT, "work.yaml")],
      open: [ENSHROUDED, NOTEPAD, PAINT],
    });
    await tell(page);
    await expectApplications(page, { Notepad: "raid", Paint: "work" });
    await expect(openOne(page, ENSHROUDED)).toBeVisible();
    await expect(openOne(page, PAINT)).toHaveCount(0);
  });
}

test("a new template can be given to an application when the window comes back to the front", async ({ page }) => {
  await openApplicationsView(page, {
    templates: { user: [WORK] },
    applications: { saved: [saved(NOTEPAD, "work.yaml")] },
  });
  await expect(templateFor(page, "Notepad").locator("option", { hasText: "raid" })).toHaveCount(0);
  await changeTemplates(page, { user: [RAID, WORK] });
  await comeBack(page);
  await expect(templateFor(page, "Notepad").locator("option", { hasText: "raid" })).toHaveCount(1);
});

const CROSSED: {
  cmd: "list_applications" | "open_applications";
  what: string;
  first: Partial<FakeApplications>;
  second: Partial<FakeApplications>;
  expectSecond: (page: Page) => Promise<void>;
}[] = [
  {
    cmd: "list_applications",
    what: "lists of applications",
    first: { saved: [saved(NOTEPAD, "raid.yaml")] },
    second: { saved: [saved(NOTEPAD, "builtin:features.yaml")] },
    expectSecond: (page) => expectApplications(page, { Notepad: "Features" }),
  },
  {
    cmd: "open_applications",
    what: "lists of open programs",
    first: { open: [PAINT] },
    second: { open: [ENSHROUDED] },
    expectSecond: async (page) => {
      await expect(openOne(page, ENSHROUDED)).toBeVisible();
      await expect(openOne(page, PAINT)).toHaveCount(0);
    },
  },
];

for (const { cmd, what, first, second, expectSecond } of CROSSED) {
  test(`of two ${what} that cross, the last one asked for is shown`, async ({ page }) => {
    await openApplicationsView(page, { applications: { saved: [saved(NOTEPAD, "work.yaml")] } });
    await addButton(page).click();
    await expect(chooseFile(page)).toBeFocused();
    await holdAnswers(page, cmd);

    await changeApplications(page, first);
    await comeBack(page);
    await expect.poll(() => heldAnswers(page, cmd)).toBeGreaterThan(0);
    const older = await heldAnswers(page, cmd);
    await changeApplications(page, second);
    await comeBack(page);
    await expect.poll(() => heldAnswers(page, cmd)).toBeGreaterThan(older);
    const all = await heldAnswers(page, cmd);

    for (let index = older; index < all; index += 1) await letAnswerGo(page, cmd, index);
    await expectSecond(page);
    // The older answers come late.
    for (let index = 0; index < older; index += 1) await letAnswerGo(page, cmd, index);
    await page.waitForTimeout(200);
    await expectSecond(page);
  });
}

/** `count` applications in the list, `Game 1`, `Game 2`… */
const games = (count: number): FakeApplication[] =>
  Array.from({ length: count }, (_, index) => ({
    program: `game${index + 1}.exe`,
    name: `Game ${index + 1}`,
    template: "raid.yaml",
  }));

test("twelve applications scroll, and neither the menu nor the templates move", async ({ page }) => {
  await openApplicationsView(page, { applications: { saved: games(12) } });
  await expect(rows(page)).toHaveCount(12);
  await expect(removeButton(page, "Game 12")).not.toBeInViewport({ ratio: 1 });
  // One thing scrolls, only downwards, and it is not the window.
  const [scroller, ...others] = await scrolling(page);
  expect(others).toEqual([]);
  expect(scroller.across).toBe(0);
  expect(["HTML", "settings-window"]).not.toContain(scroller.what);

  const [entries, template] = [await menu(page).boundingBox(), await picker(page).boundingBox()];
  const first = (await rows(page).first().boundingBox())!;
  await rows(page).first().hover();
  await page.mouse.wheel(0, 5000);
  await expect(removeButton(page, "Game 12")).toBeInViewport({ ratio: 1 });
  await expect(addButton(page)).toBeInViewport({ ratio: 1 });
  expect((await rows(page).first().boundingBox())!.y).toBeLessThan(first.y);
  expect(await menu(page).boundingBox()).toEqual(entries);
  expect(await picker(page).boundingBox()).toEqual(template);
  await expect(section(page, "Panel")).toBeInViewport({ ratio: 1 });
  await expect(picker(page)).toBeInViewport({ ratio: 1 });
});

test("in a small window everything of the applications is reached", async ({ page }) => {
  await page.setViewportSize({ width: 600, height: 400 });
  await openApplicationsView(page, { applications: { saved: THREE, open: [{ ...PAINT, program: "paint2.exe" }] } });
  for (const name of ["Panel", "Templates", "Buttons", "Applications", "Plugins"] as const) await expect(section(page, name)).toBeInViewport({ ratio: 1 });
  // The three templates and their buttons, and the one that adds.
  await expectEveryControlReached(page, 7);
  await addButton(page).click();
  await expect(adding(page)).toBeVisible();
  await expect(openOne(page, { ...PAINT, program: "paint2.exe" })).toBeFocused();
  await chooseFile(page).scrollIntoViewIfNeeded();
  await expect(chooseFile(page)).toBeInViewport({ ratio: 1 });
  const cancel = adding(page).getByRole("button", { name: "Cancel", exact: true });
  await cancel.scrollIntoViewIfNeeded();
  await expect(cancel).toBeInViewport({ ratio: 1 });
  await expect(picker(page)).toBeInViewport({ ratio: 1 });
  const scrolls = await scrolling(page);
  expect(scrolls.filter(({ across }) => across > 0)).toEqual([]);
  expect(scrolls.map(({ what }) => what).filter((what) => ["HTML", "settings-window"].includes(what))).toEqual([]);
});

test("an application with a name of 80 letters stays inside the window", async ({ page }) => {
  const name = "GAMES" + " MAMMOTH WARBAND WOW MAIN".repeat(3);
  expect(name).toHaveLength(80);
  const program = `${"mammoth-warband-".repeat(5)}.exe`;
  await openApplicationsView(page, { applications: { saved: [{ program, name, template: "raid.yaml" }, ...THREE] } });
  await expect(rows(page)).toHaveCount(4);
  const view = (await applications(page).boundingBox())!;
  const [select, remove] = [(await templateFor(page, name).boundingBox())!, (await removeButton(page, name).boundingBox())!];
  for (const [what, box] of [["its template", select], ["its button", remove]] as const) {
    expect(box.x, what).toBeGreaterThanOrEqual(view.x);
    expect(box.x + box.width, what).toBeLessThanOrEqual(view.x + view.width);
  }
  expect(select.width).toBeGreaterThan(80);
  const apart = select.x + select.width <= remove.x || select.y + select.height <= remove.y;
  expect(apart, `${JSON.stringify(select)} and ${JSON.stringify(remove)}`).toBe(true);
  expect(await scrolling(page)).toEqual([]);
});

// --- Every language Plinth has its texts in ---

/** Goes to the applications by the menu, whatever the language. */
async function goToApplications(page: Page): Promise<void> {
  // The templates have their section between the panel and the buttons now, so this is the fourth.
  await leaveSection(page);
  await menuEntries(page).nth(3).click();
  await expect(page.locator(".settings-window__applications button").first()).toBeVisible();
}

/** What each `select` of the window shows that is wider than the room it has for it. */
const cutChoices = (page: Page): Promise<string[]> =>
  page.locator("main.settings-window select").evaluateAll((selects) =>
    (selects as HTMLSelectElement[]).flatMap((select) => {
      const text = select.selectedOptions[0]?.text ?? "";
      // The same one, as wide as what it shows.
      const alone = select.cloneNode() as HTMLSelectElement;
      alone.append(new Option(text));
      alone.style.cssText = "position: absolute; width: auto; max-width: none; flex: none";
      select.after(alone);
      const { width } = alone.getBoundingClientRect();
      alone.remove();
      return width > select.getBoundingClientRect().width + 0.5 ? [text] : [];
    }),
  );

/** The rows of choices that are not in one line, by their number: a choice under another, or with its text in two lines. */
const brokenRows = (page: Page): Promise<number[]> =>
  page.locator(".settings-window__options-row").evaluateAll((all) =>
    all.flatMap((row, index) => {
      const labels = [...row.querySelectorAll("label")];
      const tops = new Set(labels.map((label) => Math.round(label.getBoundingClientRect().top)));
      const lines = labels.map((label) => {
        const range = document.createRange();
        range.selectNodeContents(label.lastChild!);
        return range.getClientRects().length;
      });
      return labels.length > 1 && tops.size === 1 && lines.every((count) => count === 1) ? [] : [index];
    }),
  );

/** All of the settings of the panel is in the window: nothing scrolls, is cut or takes a line more than it has. */
async function expectAllInView(page: Page): Promise<void> {
  await expectNothingOverflows(page);
  expect(await cutTexts(page), "texts that are cut").toEqual([]);
  expect(await cutChoices(page), "choices that are cut").toEqual([]);
  // Without the animations and the moving pictures, two lists, which are in view as the others.
  await expect(page.locator(".settings-window__options-row")).toHaveCount(4);
  const lists = page.locator(".settings-window__listed");
  await expect(lists).toHaveCount(2);
  for (const list of await lists.all()) {
    await expect(list).toBeInViewport({ ratio: 1 });
    await expect(list.locator("option")).toHaveCount(3);
  }
  // Every row has its name. What each one says under it is for the column to have room for.
  for (const row of await page.locator(".settings-window__options > .settings-window__setting").all()) {
    await expect(row).toBeInViewport({ ratio: 1 });
    await expect(row.locator(".settings-window__label")).toHaveText(/\p{L}{2}/u);
  }
  // That of the panel itself, which came later, that of the mouse and that of the windows.
  const switches = page.locator(".settings-window__setting", { has: page.locator(".settings-window__switch") });
  await expect(switches).toHaveCount(3);
  for (const each of await switches.all()) await expect(each).toBeInViewport({ ratio: 1 });
  // Each with its line.
  for (const id of ["on-screen-hint", "mouse-hint", "windows-hint"]) await expect(page.locator(`#${id}`)).not.toBeEmpty();
  expect(await brokenRows(page), "rows of choices in more than a line").toEqual([]);
  await expect(language(page)).toBeInViewport({ ratio: 1 });
  await expect(contrastCheck(page)).toBeInViewport({ ratio: 1 });
}

/** The moving pictures in each language: the name of the setting, and its choices, each with what it does. */
const MOVING_PICTURES: Record<UiLanguage, { title: string; choices: [string, string][] }> = {
  en: {
    title: "Moving pictures",
    choices: [
      ["Quality", "As they are drawn"],
      ["Balanced", "10 pictures a second, where it can be done"],
      ["Performance", "They stand still"],
    ],
  },
  es: {
    title: "Dibujos en movimiento",
    choices: [
      ["Calidad", "Como están dibujados"],
      ["Equilibrado", "A 10 imágenes por segundo, donde se puede"],
      ["Rendimiento", "Quietos"],
    ],
  },
  "pt-BR": {
    title: "Imagens em movimento",
    choices: [
      ["Qualidade", "Como foram desenhadas"],
      ["Equilibrado", "A 10 imagens por segundo, onde é possível"],
      ["Desempenho", "Paradas"],
    ],
  },
  fr: {
    title: "Images animées",
    choices: [
      ["Qualité", "Telles qu’elles sont dessinées"],
      ["Équilibré", "10 images par seconde, si possible"],
      ["Performances", "Immobiles"],
    ],
  },
  de: {
    title: "Bewegte Bilder",
    choices: [
      ["Qualität", "Wie gezeichnet"],
      ["Ausgewogen", "10 Bilder pro Sekunde, wo es geht"],
      ["Leistung", "Sie stehen still"],
    ],
  },
  pl: {
    title: "Ruchome obrazy",
    choices: [
      ["Jakość", "Tak, jak je narysowano"],
      ["Równowaga", "10 klatek na sekundę, gdzie się da"],
      ["Wydajność", "Nieruchome"],
    ],
  },
  ru: {
    title: "Движущиеся рисунки",
    choices: [
      ["Качество", "Как нарисованы"],
      ["Баланс", "10 кадров в секунду, где возможно"],
      ["Скорость", "Неподвижны"],
    ],
  },
  "zh-Hans": {
    title: "动态图像",
    choices: [
      ["质量", "按原样播放"],
      ["平衡", "可行时每秒 10 帧"],
      ["性能", "静止不动"],
    ],
  },
  ja: {
    title: "動く画像",
    choices: [
      ["品質", "描かれたとおりに動きます"],
      ["バランス", "可能なら 1 秒に 10 コマ"],
      ["パフォーマンス", "静止します"],
    ],
  },
  ko: {
    title: "움직이는 그림",
    choices: [
      ["품질", "그려진 그대로 움직입니다"],
      ["균형", "가능하면 초당 10장"],
      ["성능", "멈춰 있습니다"],
    ],
  },
};

/**
 * Whether `text` is on screen, whole, somewhere in the window: under a setting, beside it or in what a list
 * shows. Where is for whoever draws it to say.
 */
const isInSight = (page: Page, text: string): Promise<boolean> =>
  page.locator("main.settings-window").evaluate((main, sought) => {
    const isWhole = ({ left, top, right, bottom, width, height }: DOMRect) =>
      width > 1 && height > 1 && left >= 0 && top >= 0 && right <= innerWidth && bottom <= innerHeight;
    const shown = [...main.querySelectorAll("select")].filter(
      (select) => select.selectedOptions[0]?.text.includes(sought) && isWhole(select.getBoundingClientRect()),
    );
    if (shown.length > 0) return true;
    const texts = document.createTreeWalker(main, NodeFilter.SHOW_TEXT);
    while (texts.nextNode()) {
      const { parentElement, textContent } = texts.currentNode;
      if (parentElement === null || parentElement.closest("option") !== null || !textContent?.includes(sought)) continue;
      const range = document.createRange();
      range.selectNodeContents(texts.currentNode);
      if (isWhole(range.getBoundingClientRect()) && parentElement.checkVisibility({ visibilityProperty: true })) return true;
    }
    return false;
  }, text);

/** The two templates of the user, which the applications have. */
const MINE: FakeOptions["templates"] = { user: [RAID, WORK] };

const CALCULATOR: OpenApplication = { program: "calc.exe", name: "Calculator", title: "Calculator" };

/** What the applications show in each of their states: what the backend has, and how it is reached. */
const APPLICATION_STATES: { name: string; options: FakeOptions; reach?: (page: Page) => Promise<void> }[] = [
  { name: "none", options: { templates: MINE } },
  { name: "three", options: { templates: MINE, applications: { saved: THREE } } },
  {
    name: "one with a problem",
    options: { templates: MINE, applications: { saved: [saved(NOTEPAD, "old.yaml")] } },
  },
  {
    name: "adding one",
    options: { templates: MINE, applications: { open: [CALCULATOR] } },
    reach: async (page) => {
      await page.locator(".settings-window__applications button").last().click();
      await expect(page.locator(".settings-window__open-item")).toBeVisible();
    },
  },
  {
    name: "adding one with nothing open",
    options: { templates: MINE, applications: { open: [] } },
    reach: async (page) => {
      await page.locator(".settings-window__applications button").last().click();
      await expect(page.locator(".settings-window__add button")).toHaveCount(2);
    },
  },
  {
    name: "one without a template yet",
    options: { templates: MINE, applications: { saved: THREE, open: [CALCULATOR] } },
    reach: async (page) => {
      await page.locator(".settings-window__applications button").last().click();
      await page.locator(".settings-window__open-item").click();
      await expect(page.locator(".settings-window__application[data-pending] select")).toBeFocused();
    },
  },
];

/** Every language Plinth has its texts in. */
const SPOKEN = Object.keys(CATALOGUES) as UiLanguage[];

/** How 2.08 and 4.5 are written in each one, by hand. */
const RATIOS: Record<UiLanguage, [string, string]> = {
  en: ["2.0", "4.5"],
  es: ["2,0", "4,5"],
  "pt-BR": ["2,0", "4,5"],
  fr: ["2,0", "4,5"],
  de: ["2,0", "4,5"],
  pl: ["2,0", "4,5"],
  ru: ["2,0", "4,5"],
  "zh-Hans": ["2.0", "4.5"],
  ja: ["2.0", "4.5"],
  ko: ["2.0", "4.5"],
};

for (const tag of SPOKEN) {
  test(`in ${tag} a contrast is written with its decimals`, async ({ page }) => {
    await openSpeaking(page, tag, { contrast: contrastProblems(1) });
    const line = contrastCheck(page).getByRole("listitem").first();
    for (const ratio of RATIOS[tag]) await expect(line).toContainText(`${ratio}:1`);
  });
}

for (const tag of SPOKEN) {
  test(`in ${tag} all that can be wrong with a widget is read whole`, async ({ page }) => {
    await openSpeaking(page, tag, { widgetChecks: WIDGET_CHECKS });
    const lines = contrastCheck(page).getByRole("listitem");
    await expect(lines).toHaveCount(WIDGET_CHECKS.length);
    for (const line of await lines.all()) {
      await line.scrollIntoViewIfNeeded();
      const cut = await line.evaluate((each) => each.scrollWidth > each.clientWidth + 1 || each.getBoundingClientRect().right > innerWidth);
      expect(cut, (await line.textContent()) ?? "").toBe(false);
    }
  });
}

// --- As large as its content ---

/** How much more height than it has the window needs for nothing in it to scroll. */
const heightMissing = async (page: Page): Promise<number> =>
  Math.max(...(await Promise.all(SCROLLERS.map(async (selector) => (await overflowOf(page, selector)).down))));

/** More under `Template check` than the window opens with room for. */
const TOO_MUCH: FakeOptions = { displays: THREE_DISPLAYS, contrast: contrastProblems(12) };

for (const tag of SPOKEN) {
  test(`in ${tag} the window is as large as its content needs, and nothing scrolls with it`, async ({ page }) => {
    await widenLetters(page, tag);
    await giveWindow(page);
    await openSpeaking(page, tag, TOO_MUCH);
    const { height } = await expectFits(page, `${tag}: Panel, with 12 contrast problems`);
    expect(height).toBeGreaterThan(660);
    await expect(contrastCheck(page).getByRole("listitem").last()).toBeInViewport({ ratio: 1 });
  });
}

test("both sizes are asked for at once, in whole pixels, and once", async ({ page }) => {
  await giveWindow(page);
  await openSpeaking(page, "de", { ...fullColumns(KEY_SIZE_LINES[5]), contrast: contrastProblems(12) });
  await settled(page);
  const asked = await sizesAsked(page);
  expect(asked).toHaveLength(1);
  expect(asked[0]).toEqual({ width: expect.any(Number), height: expect.any(Number) });
  for (const side of Object.values(asked[0])) expect(Number.isInteger(side)).toBe(true);
  // What it has is not asked for less than it is.
  expect(asked[0].width).toBeGreaterThanOrEqual(1040);
  expect(asked[0].height).toBeGreaterThan(660);
  expect(await sizeOf(page)).toEqual(asked[0]);
});

test("the same size is not asked for twice in a row", async ({ page }) => {
  // The display has no room for more: the window stays as it was.
  await giveWindow(page, { room: { width: 1040, height: 660 } });
  await openSpeaking(page, "en", TOO_MUCH);
  await settled(page);
  const asked = await sizesAsked(page);
  expect(asked).toHaveLength(1);

  await choice(page, "Left").click();
  await expect(page.getByRole("radio", { name: "Left", exact: true })).toBeChecked();
  await emitSettingsChanged(page, { keepMouseOff: false });
  await expect(page.getByRole("checkbox", { name: "Keep the mouse off the panel" })).not.toBeChecked();
  await settled(page);
  expect(await sizesAsked(page)).toEqual(asked);

  // Nor when the user changes its size, and the content is the same.
  await resizeByHand(page, { width: 1040, height: 700 });
  await settled(page);
  expect(await sizesAsked(page)).toEqual(asked);
});

test("a language that takes more room asks for it again, once", async ({ page }) => {
  await giveWindow(page);
  await openSpeaking(page, "en", TOO_MUCH);
  await settled(page);
  const [asked, inEnglish] = [await sizesAsked(page), await sizeOf(page)];

  await language(page).selectOption({ label: "Русский" });
  await expect(page.locator("html")).toHaveAttribute("lang", "ru");
  await expectNothingOverflows(page);
  expect((await sizesAsked(page)).length).toBe(asked.length + 1);
  const inRussian = await sizeOf(page);
  expect(inRussian.width * inRussian.height).toBeGreaterThan(inEnglish.width * inEnglish.height);
  // Back at the first one it stays as it is: there is room for both.
  await language(page).selectOption({ label: "English" });
  await expect(page.locator("html")).toHaveAttribute("lang", "en");
  await settled(page);
  expect(await sizeOf(page)).toEqual(inRussian);
  expect((await sizesAsked(page)).length).toBe(asked.length + 1);
});

test("a template that needs more height asks for it with the settings open", async ({ page }) => {
  await giveWindow(page);
  await openSpeaking(page, "en", { displays: THREE_DISPLAYS });
  await expectAllInView(page);
  const before = await sizesAsked(page);

  await emitPanelChanged(page, { contrast: contrastProblems(12) });
  await expect(contrastCheck(page).getByRole("listitem")).toHaveCount(12);
  await expectNothingOverflows(page);
  expect((await sizesAsked(page)).length).toBe(before.length + 1);
});

test("a refusal at the foot asks for no more height", async ({ page }) => {
  await giveWindow(page);
  await openSpeaking(page, "en", { ...TOO_MUCH, refuse: REFUSAL });
  await expectNothingOverflows(page);
  const asked = await sizesAsked(page);

  await choice(page, "DISPLAY2, 1920 × 480").click();
  await expect(page.getByRole("alert")).toHaveText(asRead(REFUSAL));
  // It takes its height from the settings, which scroll meanwhile.
  await settled(page);
  expect(await heightMissing(page)).toBeGreaterThan(0);
  expect(await sizesAsked(page)).toEqual(asked);

  // Nor does it as it goes.
  await choice(page, "Window").click();
  await expect(page.getByRole("alert")).toHaveCount(0);
  await settled(page);
  expect(await sizesAsked(page)).toEqual(asked);
});

test("the foot is not in the height asked for", async ({ page }) => {
  await giveWindow(page);
  await openSpeaking(page, "en", { displays: THREE_DISPLAYS, refuse: REFUSAL });
  await choice(page, "DISPLAY2, 1920 × 480").click();
  const alert = page.getByRole("alert");
  await expect(alert).toHaveText(asRead(REFUSAL));

  // More to say comes with the refusal still there.
  await emitPanelChanged(page, { contrast: contrastProblems(12) });
  await expect(contrastCheck(page).getByRole("listitem")).toHaveCount(12);
  await expect(alert).toBeVisible();
  await settled(page);

  await choice(page, "Window").click();
  await expect(alert).toHaveCount(0);
  await expectNothingOverflows(page);
  const { width, height } = await sizeOf(page);
  await resizeByHand(page, { width, height: height - 8 });
  expect(await heightMissing(page), "and it is not taller than it needs").toBeGreaterThan(0);
});

test("a long list of applications scrolls, and asks for no more than a short one", async ({ page, context }) => {
  const sizes: Size[] = [];
  for (const [of, count] of [[page, 3], [await context.newPage(), 30]] as const) {
    const many = Array.from({ length: count }, (_, index) => saved({ program: `game${index}.exe`, name: `Game ${index}`, title: "" }, "raid.yaml"));
    await giveWindow(of);
    await openApplicationsView(of, { applications: { saved: many } });
    await expect(rows(of)).toHaveCount(count);
    await settled(of);
    sizes.push(await sizeOf(of));
    if (count === 30) expect((await scrolling(of)).map(({ what }) => what)).toEqual(["settings-window__applications"]);
  }
  expect(sizes[1]).toEqual(sizes[0]);
});

for (const tag of SPOKEN) {
  test(`in ${tag} the column has room for both lists, whatever is chosen in them`, async ({ page }) => {
    const { title, choices } = MOVING_PICTURES[tag];
    const pictures = page.getByRole("combobox", { name: title, exact: true });
    const motion = page.getByRole("combobox", { name: CATALOGUES[tag].settings.motion.title, exact: true });
    // The most the column holds, with each of the two longest lines of `Key size`: which one is longer is of the language.
    for (const full of [KEY_SIZE_LINES[2], KEY_SIZE_LINES[5]]) {
      await giveWindow(page);
      await openSpeaking(page, tag, fullColumns(full));
      await expect(pictures.locator("option")).toHaveText(choices.map(([name]) => name));
      for (const how of ["always", "system", "reduced"]) {
        await motion.selectOption(how);
        for (const [name, does] of choices) {
          await pictures.selectOption({ label: name });
          await expect(pictures.locator("option:checked")).toHaveText([name]);
          await settled(page);
          await expect.poll(() => isInSight(page, does), `what «${name}» does, in sight`).toBe(true);
          const over = await overflowOf(page, ".settings-window__options");
          expect(over, `${how} and ${name}: ${over.down}px too many`).toEqual(NO_OVERFLOW);
          expect(await cutTexts(page), `${how} and ${name}`).toEqual([]);
          expect(await cutChoices(page), `${how} and ${name}`).toEqual([]);
        }
      }
      await expectAllInView(page);
      // The next one is another window: the same address would only go to its `#settings`.
      await page.goto("about:blank");
    }
  });

  for (const full of KEY_SIZE_LINES) {
    test(`in ${tag} every setting is in view with the columns full: ${full.line}`, async ({ page }) => {
      await widenLetters(page, tag);
      await giveWindow(page);
      await openSpeaking(page, tag, fullColumns(full));
      await expect(waitingLine(page)).toBeVisible();
      await expectAllInView(page);
      // What is said of the size of the keys is one line, whatever it is.
      await expectFits(page, `${tag}: Panel, with the columns full: ${full.line}`);
    });
  }

  for (const { name, options, displays } of DESKS) {
    test(`in ${tag} every setting is in view with ${name}`, async ({ page }) => {
      await giveWindow(page);
      await openSpeaking(page, tag, options);
      await expect(page.locator(".display-map__display")).toHaveCount(displays);
      await expectAllInView(page);
    });
  }

  test(`in ${tag} every setting is in view with the panel off`, async ({ page }) => {
    const full = fullColumns(KEY_SIZE_LINES[2]);
    await giveWindow(page);
    await openSpeaking(page, tag, { ...full, saved: { ...full.saved, onScreen: false } });
    await expect(page.locator(".settings-window__switch").first()).not.toBeChecked();
    await expectAllInView(page);
  });

  test(`in ${tag} every setting is in view under a template that waits`, async ({ page }) => {
    await giveWindow(page);
    await openSpeaking(page, tag, { displays: THREE_DISPLAYS, templates: { waiting: RAID_NAMED, user: [RAID] } });
    await expect(waitingLine(page)).toBeInViewport({ ratio: 1 });
    await expectAllInView(page);
  });

  test(`in ${tag} every setting is reached on a display of 1024 pixels of width`, async ({ page }) => {
    // It has no room for more: what does not fit is reached by scrolling, and never sideways.
    const room = { width: 1008, height: 730 };
    await giveWindow(page, { opened: room, room });
    await openSpeaking(page, tag, { displays: THREE_DISPLAYS });
    await settled(page);
    expect(await page.evaluate(unreached)).toEqual([]);
    for (const selector of SCROLLERS) expect((await overflowOf(page, selector)).across, selector).toBe(0);
    for (const entry of await menuEntries(page).all()) {
      expect(await entry.evaluate((button) => button.scrollWidth - button.clientWidth)).toBe(0);
    }
  });

  test(`in ${tag} everything is reached in a small window`, async ({ page }) => {
    await page.setViewportSize({ width: 600, height: 400 });
    await openSpeaking(page, tag, { displays: THREE_DISPLAYS });
    // It scrolls whole, and only downwards.
    expect((await overflowOf(page, ".settings-window__body")).down).toBeGreaterThan(0);
    expect(await overflowOf(page, ".settings-window__options")).toEqual(NO_OVERFLOW);
    for (const selector of SCROLLERS) expect((await overflowOf(page, selector)).across, selector).toBe(0);
    expect(await cutChoices(page)).toEqual([]);
    expect(await brokenRows(page)).toEqual([]);
    for (const entry of await menuEntries(page).all()) await expect(entry).toBeInViewport({ ratio: 1 });
    const labels = page.locator(".settings-window__body label");
    // Three displays, nine choices, the panel itself, the mouse, the windows, which came later, the names of the
    // animations and of the moving pictures, whose three choices are a list, and the language.
    await expect(labels).toHaveCount(18);
    const lists = page.locator(".settings-window__listed > select");
    await expect(lists).toHaveCount(2);
    for (const list of await lists.all()) {
      await list.scrollIntoViewIfNeeded();
      await expect(list).toBeInViewport({ ratio: 1 });
    }
    for (const label of await labels.all()) {
      await label.scrollIntoViewIfNeeded();
      await expect(label).toBeInViewport({ ratio: 1 });
    }
    await wheelTo(page, ".settings-window__body", contrastCheck(page).locator("p").last());
  });

  for (const { name, options, reach } of APPLICATION_STATES) {
    test(`in ${tag} the applications are whole: ${name}`, async ({ page }) => {
      await widenLetters(page, tag);
      await giveWindow(page);
      await openSpeaking(page, tag, options);
      await goToApplications(page);
      await reach?.(page);
      await expectFits(page, `${tag}: Applications, ${name}`);
      expect(await scrolling(page)).toEqual([]);
      expect(await cutTexts(page)).toEqual([]);
      expect(await cutChoices(page)).toEqual([]);

      // In a small one, it only scrolls downwards.
      await page.setViewportSize({ width: 600, height: 400 });
      expect((await scrolling(page)).filter(({ across }) => across > 0)).toEqual([]);
      const controls = page.locator(".settings-window__applications :is(button, select)");
      for (const control of await controls.all()) {
        await control.scrollIntoViewIfNeeded();
        await expect(control).toBeInViewport({ ratio: 1 });
      }
    });
  }
}

/** What the window says, on screen or to a screen reader, without what is on the small panel. */
const saidIn = (page: Page): Promise<string[]> =>
  page.locator("main.settings-window").evaluate((main) => {
    const apart = (element: Element | null) => element?.closest(".panel-miniature") !== null;
    const said: string[] = [];
    const texts = document.createTreeWalker(main, NodeFilter.SHOW_TEXT);
    while (texts.nextNode()) if (!apart(texts.currentNode.parentElement)) said.push(texts.currentNode.textContent ?? "");
    for (const element of main.querySelectorAll("*")) {
      if (apart(element)) continue;
      for (const name of ["aria-label", "title", "label", "placeholder"]) said.push(element.getAttribute(name) ?? "");
    }
    return said.map((text) => text.trim()).filter((text) => /\p{L}{2}/u.test(text));
  });

/** All there is to read of Performance Meter: whose each number is, one that was moved, and why it stopped. */
const PLUGIN_STATES: { name: string; options: FakeOptions }[] = [
  {
    name: "with numbers of all",
    options: {
      templates: { active: RAID_NAMED, ...MINE },
      plugins: {
        templates: { [RAID_NAMED.key]: { cpu_warn: 60, cpu_alarm: 75 } },
        mine: { cpu_alarm: 40, memory_warn: 88 },
        usedBy: [{ title: "raid", buttons: 1 }, { title: "work", buttons: 2 }],
      },
    },
  },
  { name: "on no template", options: {} },
  { name: "stopped", options: { plugins: { stopped: "outOfTime" } } },
  { name: "off", options: { plugins: { off: true } } },
];

/** What there is to read in the window that needs more than one state of it, with the names and texts Rust gives. */
const READ_STATES: { name: string; options: FakeOptions; reach?: (page: Page) => Promise<void> }[] = [
  { name: "the panel, and no template of the user", options: { displays: THREE_DISPLAYS } },
  { name: "with a display missing", options: { saved: { monitor: "\\\\.\\DISPLAY9", fullScreen: true } } },
  {
    name: "with a template that waits for its display",
    options: {
      saved: { monitor: "\\\\.\\DISPLAY9", fullScreen: true },
      templates: { waiting: RAID_NAMED, ...MINE },
    },
  },
  {
    name: "with a template that does not fit",
    options: { templates: { waiting: RAID_NAMED, ...MINE } },
  },
  {
    name: "with an application in use",
    options: {
      templates: { app: "Notepad", waiting: DEFAULT_TEMPLATES.active, active: { key: "work.yaml", label: "work" }, ...MINE },
      applications: { saved: THREE, inUse: "notepad.exe" },
    },
  },
  {
    name: "with a question on the panel",
    options: {
      templates: { app: "Notepad", active: { key: "work.yaml", label: "work" }, ...MINE },
      applications: { saved: THREE, inUse: "notepad.exe" },
      asked: "raid.yaml",
    },
  },
  {
    name: "with a display that no template fits",
    options: { displays: THREE_DISPLAYS, saved: { monitor: TOUCH.id, fullScreen: true } },
    reach: async (page) => {
      await emitDisplaysChanged(page, THREE_DISPLAYS, { monitor: WIDE.id, fullScreen: false });
      await expect(page.locator(".settings-window__missing")).toBeVisible();
    },
  },
  { name: "with the panel locked", options: { locked: true } },
  { name: "with contrast problems", options: { contrast: contrastProblems(2) } },
  { name: "with Fixed keys and every size", options: { ...inARow(7), saved: { layout: "fixed", keySize: "large" } } },
  { name: "with Fixed keys and Large too big", options: { ...inARow(8), saved: { layout: "fixed", keySize: "large" } } },
  { name: "with Fixed keys and only Small", options: { ...inARow(9), saved: { layout: "fixed", keySize: "medium" } } },
  { name: "with a template that sets its keys", options: { ...withItsOwnKeys(7), saved: { layout: "fixed" } } },
  { name: "with the animations of Windows", options: { motion: "system" } },
  { name: "with reduced motion", options: { motion: "reduced" } },
  { name: "with the moving pictures balanced", options: { movingPictures: "balanced" } },
  { name: "with the moving pictures still", options: { movingPictures: "performance" } },
  ...PLUGIN_STATES.map(({ name, options }) => ({
    name: `the plugins, ${name}`,
    options,
    reach: async (page: Page) => {
      await menuEntries(page).last().click();
      await expect(page.locator(".settings-window__section").getByRole("checkbox")).toBeVisible();
    },
  })),
  ...APPLICATION_STATES.map(({ name, options, reach }) => ({
    name: `the applications, ${name}`,
    options,
    reach: async (page: Page) => {
      await goToApplications(page);
      await reach?.(page);
    },
  })),
];

/** What is the same in every language: names of displays, languages, programs and templates, the tokens of a theme, and Rust's own texts. */
const NAMES =
  /^(DISPLAY\d$|DISPLAY\d, \d+ × \d+$|Night Shift$|Desktop$|Features$|raid$|work$|old$|Performance Meter$|Plugins$|is no longer in its folder$|Notepad$|Paint$|Enshrouded$|Calculator(, |$)|[\w-]+\.exe$)/;

/** The texts of `tag` that its catalogue says are as in English. */
function sameIn(tag: UiLanguage): unknown[] {
  return (sameAsEnglish[tag] ?? []).map((path) =>
    path.split(".").reduce<unknown>((zone, key) => (zone as Record<string, unknown>)[key], CATALOGUES[tag]),
  );
}

for (const tag of SPOKEN.filter((each) => each !== "en")) {
  for (const { name, options, reach } of READ_STATES) {
    test(`nothing of the window is left in English in ${tag}: ${name}`, async ({ page, context }) => {
      const inEnglish = await context.newPage();
      await inEnglish.setViewportSize({ width: 1040, height: 660 });
      const said: string[][] = [];
      for (const [each, speaks] of [[inEnglish, "en"], [page, tag]] as const) {
        await openSpeaking(each, speaks, options);
        await reach?.(each);
        said.push(await saidIn(each));
      }
      const [english, other] = said;
      expect(other.length).toBeGreaterThan(10);
      const own = TEN_LANGUAGES.map((one) => one.name);
      const same = sameIn(tag);
      const left = other.filter((text) => english.includes(text) && !NAMES.test(text) && !own.includes(text) && !same.includes(text));
      expect([...new Set(left)]).toEqual([]);
    });
  }
}
