import { cpSync, existsSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";

import { expect, test as base } from "@playwright/test";

import { shot, startPlinth } from "./plinth.mjs";
import { atRest, wrapped } from "./settingsSize.mjs";
import {
  chord,
  click,
  closeDialogs,
  closeWindow,
  dialogTexts,
  drag,
  fileDialog,
  isAbove,
  maximize,
  monitorNames,
  panelIsVisible,
  pickFile,
  resize,
  resolution,
  setResolution,
  settingsWindow,
  toFront,
  watchOpening,
  windowSize,
} from "./windows.mjs";

const TEMPLATE = fileURLToPath(new URL("./panel", import.meta.url));

/** The limit of what Windows has to do: move a window, or change the resolution and say so. */
const DONE = { timeout: 15_000 };

/** A resolution that is not the one the display has. */
const OTHER = { width: 1280, height: 720 };

/** The real panel, as a window on the main display, with Plinth settings open. It is closed even if the test fails. */
const test = base.extend({
  // Playwright reads the first parameter: it has to be a pattern.
  plinth: async ({}, use) => {
    const plinth = await startPlinth({ template: TEMPLATE, settings: true });
    try {
      await use(plinth);
    } finally {
      await plinth.stop();
    }
  },
});

test.describe.configure({ timeout: 120_000 });

/** A resolution as the map writes it. */
const written = ({ width, height }) => `${width} × ${height}`;

const radio = (settings, name) => settings.getByRole("radio", { name, exact: true });

/** The main display in the map, with the resolution `size`. */
const mainDisplay = (settings, size) =>
  settings.locator(".display-map__display", {
    has: settings.getByRole("radio", { name: new RegExp(`, ${written(size)}, main display$`) }),
  });

/** The line that says where the panel is. */
const where = (settings) => settings.locator(".settings-window__where");

/** Picks the choice `name`, by what is drawn of it: its label. */
const pick = (settings, name) => settings.locator("label", { has: radio(settings, name) }).click();

/** Until the window of the panel is exactly at `place`, in physical pixels. */
const expectPanelAt = (plinth, place) =>
  expect.poll(async () => windowSize(await plinth.hwnd()), { ...DONE, message: "where the panel is" }).toEqual(place);

/** The panel as a window on the main display: 900 × 300, at 100,100 from its corner, in the scale of the display. */
async function panelWindow({ page }) {
  const scale = await page.evaluate(() => devicePixelRatio);
  const physical = (logical) => Math.round(logical * scale);
  return { x: physical(100), y: physical(100), width: physical(900), height: physical(300) };
}

/** The size of the page of the settings, in CSS pixels. */
const inner = (settings) => settings.evaluate(() => ({ width: innerWidth, height: innerHeight }));

/**
 * The `height` of the page of the settings, what the `frame` of its window adds to it, and the `room`
 * of the display without its taskbar, in CSS pixels.
 */
async function heights({ settingsPage: settings, child }) {
  const [height, room, scale] = await settings.evaluate(() => [innerHeight, screen.availHeight, devicePixelRatio]);
  const outer = await windowSize(await settingsWindow(child.pid));
  return { height, frame: outer.height / scale - height, room };
}

test("the settings open whole where they fit, and as large as the display where they do not", async ({ plinth }) => {
  const before = await resolution();
  try {
    await setResolution(OTHER.width, OTHER.height);
    const again = await plinth.restart();
    const { settingsPage } = again;
    // Too low for the 660 with a title bar and a taskbar: the window takes the height there is, and the width it needs.
    const { inner, room, out } = await atRest(again);
    expect(inner.width).toBeGreaterThanOrEqual(1040);
    expect(Math.abs(inner.height - Math.min(660, room.height))).toBeLessThanOrEqual(1);
    expect(out).toBeLessThanOrEqual(1);
    expect(await wrapped(settingsPage)).toEqual([]);
    await shot(settingsPage, "settings-whole");
  } finally {
    await setResolution(before.width, before.height);
  }

  const last = await plinth.restart();
  const { settingsPage: settings } = last;
  const { inner, room, out } = await atRest(last);
  expect(inner.height).toBeGreaterThanOrEqual(Math.min(660, room.height) - 1);
  expect(inner.width).toBeGreaterThanOrEqual(Math.min(1040, room.width) - 1);
  expect(out).toBeLessThanOrEqual(1);

  const size = await resolution();
  const main = mainDisplay(settings, size);
  await expect(main).toHaveCount(1);
  await expect(main.getByText(written(size), { exact: true })).toBeVisible();
  await expect(main.getByRole("radio")).toBeChecked();
  await expect(radio(settings, "Window")).toBeChecked();
  // On the panel, with the menu that goes to the applications.
  const menu = settings.getByRole("navigation", { name: "Sections", exact: true });
  // The templates have their section between the panel and the buttons now.
  await expect(menu.getByRole("button")).toHaveText(["Panel", "Templates", "Buttons", "Applications", "Plugins"]);
  await expect(menu.getByRole("button", { name: "Panel", exact: true })).toHaveAttribute("aria-current", "page");
  expect(await scrolling(settings)).toEqual([]);
  await shot(settings, "settings");
});

/** The two lists of the panel: how it moves, and how much its pictures do. */
const LISTS = ".settings-window__listed > select";

// With the letters of Windows: a line that wraps takes the room of the last setting.
for (const [language, tag] of [
  ["ru-RU", "ru"],
  ["de-DE", "de"],
  ["pl-PL", "pl"],
  ["en-US", "en"],
  ["es-ES", "es"],
  ["pt-BR", "pt-BR"],
  ["fr-FR", "fr"],
  ["zh-CN", "zh-Hans"],
  ["ja-JP", "ja"],
  ["ko-KR", "ko"],
]) {
  test(`the_panel_settings_fit_with_the_letters_of_windows in ${tag}`, async () => {
    const before = await resolution();
    let plinth;
    try {
      const isRoomy = before.width >= 1280 && before.height >= 800;
      for (const { width, height } of isRoomy ? [] : TALL) {
        if (await setResolution(width, height).then(() => true, () => false)) break;
      }
      plinth = await startPlinth({ template: TEMPLATE, settings: true, language });
      const { settingsPage: settings } = plinth;
      await expect(settings.locator("html")).toHaveAttribute("lang", tag);
      await settings.evaluate(() => document.fonts.ready);
      const opened = await atRest(plinth);
      console.log(`${tag}: the panel asks for ${opened.inner.width} × ${opened.inner.height}`);
      expect.soft(opened.out).toBeLessThanOrEqual(1);
      expect.soft(await wrapped(settings)).toEqual([]);
      await shot(settings, `settings-${tag}`);
      expect.soft(await scrolling(settings)).toEqual([]);
      // That of the mouse was of two in four of them, while the window did not grow across.
      for (const [id, most] of [["mouse-hint", 1], ["windows-hint", 1]]) {
        const lines = await settings.locator(`#${id}`).evaluate((hint) => hint.getBoundingClientRect().height / 16);
        expect.soft(lines, `lines of ${id}`).toBe(most);
      }
      const lists = settings.locator(LISTS);
      await expect(lists).toHaveCount(2);
      const spare = [];
      for (const motion of ["always", "system", "reduced"]) {
        await lists.nth(0).selectOption(motion);
        for (const pictures of ["quality", "balanced", "performance"]) {
          await lists.nth(1).selectOption(pictures);
          await expect(lists.nth(0)).toHaveValue(motion);
          await expect(lists.nth(1)).toHaveValue(pictures);
          await atRest(plinth);
          expect.soft(await scrolling(settings), `${motion} and ${pictures}`).toEqual([]);
          expect.soft(await wrapped(settings), `${motion} and ${pictures}`).toEqual([]);
          spare.push(
            await settings.locator(".settings-window__options").evaluate((options) => {
              const last = options.lastElementChild.getBoundingClientRect().bottom;
              return options.getBoundingClientRect().bottom - last;
            }),
          );
        }
      }
      console.log(`${tag}: ${Math.min(...spare)}px to spare at least under the last setting`);
    } finally {
      if (plinth) await plinth.stop();
      await setResolution(before.width, before.height);
    }
  });
}

test("the moving pictures change on the panel at once, and are still so when Plinth starts again", async ({ plinth }) => {
  const saved = ({ dir }) => JSON.parse(readFileSync(join(dir, "prefs.json"), "utf8")).moving_pictures;
  const pictures = ({ settingsPage }) => settingsPage.getByRole("combobox", { name: "Moving pictures", exact: true });
  const background = ({ page }) => page.locator(".panel").evaluate((panel) => getComputedStyle(panel).backgroundImage);
  // Night Shift, whose cabin can be slowed.
  await picker(plinth.settingsPage).selectOption("builtin:desktop/");
  await expect.poll(() => background(plinth), DONE).toMatch(/^url\("data:image\/webp/);
  await expect(pictures(plinth)).toHaveValue("quality");
  const drawn = await background(plinth);
  /** How many slowed ones the panel sends: megabytes that only Balanced paints. */
  const slowedOnes = ({ page }) =>
    page.evaluate(async () => {
      const images = await window.__TAURI_INTERNALS__.invoke("template_images");
      return Object.keys(images).filter((id) => id.endsWith("-balanced")).length;
    });
  expect(await slowedOnes(plinth)).toBe(0);

  await pictures(plinth).selectOption({ label: "Balanced" });
  await expect.poll(() => background(plinth), DONE).not.toBe(drawn);
  const slowed = await background(plinth);
  expect(slowed).toMatch(/^url\("data:image\/webp/);
  expect(slowed.length).toBeLessThan(drawn.length);
  expect(await slowedOnes(plinth)).toBeGreaterThan(0);
  expect(saved(plinth)).toBe("balanced");

  await pictures(plinth).selectOption({ label: "Performance" });
  await expect.poll(() => background(plinth), DONE).toMatch(/^url\("data:image\/png/);
  expect(await slowedOnes(plinth)).toBe(0);
  expect(saved(plinth)).toBe("performance");

  const again = await plinth.restart();
  await expect(pictures(again)).toHaveValue("performance");
  await expect.poll(() => background(again), DONE).toMatch(/^url\("data:image\/png/);
});

test("the map calls the displays as Windows does", async ({ plinth: { settingsPage: settings } }) => {
  const names = await monitorNames();
  const drawn = await settings.locator(".display-map__name").allTextContents();
  console.log(`Windows names ${JSON.stringify(names)}, and the map ${JSON.stringify(drawn)}`);
  test.skip(names.length === 0, "Windows gives no monitor a name");

  // Without what the map adds: the mark of the main display, and the number of two with one name.
  const called = drawn.map((text) => text.replace(/ · main$/, "").replace(/ \(DISPLAY\d+\)$/, ""));
  for (const name of names) expect(called).toContain(name.trim());
  await shot(settings, "settings-names");
});

test("full screen and window move the panel, and the settings say so", async ({ plinth }) => {
  const { settingsPage: settings } = plinth;
  const size = await resolution();
  const asWindow = await panelWindow(plinth);
  const name = (await mainDisplay(settings, size).getByRole("radio").getAttribute("aria-label")).split(",")[0];
  await expect(where(settings)).toHaveText(`Window on ${name}`);
  await expectPanelAt(plinth, asWindow);

  await pick(settings, "Full screen");
  await expectPanelAt(plinth, { x: 0, y: 0, ...size });
  await expect(where(settings)).toHaveText(`Full screen on ${name}`);
  await expect(radio(settings, "Full screen")).toBeChecked();
  await shot(settings, "settings-full-screen");

  await pick(settings, "Window");
  await expectPanelAt(plinth, asWindow);
  await expect(where(settings)).toHaveText(`Window on ${name}`);
  await expect(radio(settings, "Window")).toBeChecked();
});

/** The switch that takes the panel off this computer and puts it back. */
const onThisPc = (settings) => settings.getByRole("checkbox", { name: "Show the panel on this PC", exact: true });

/** Until the panel is in view, or is not. */
const expectVisible = (plinth, isIt) =>
  expect.poll(() => panelIsVisible(plinth.child.pid), { ...DONE, message: "the panel is in view" }).toBe(isIt);

/** The panel is out of view, and stays so for a while. */
async function expectStaysHidden(plinth, why) {
  await expectVisible(plinth, false);
  for (let looks = 0; looks < 4; looks += 1) {
    await new Promise((done) => setTimeout(done, 500));
    expect(await panelIsVisible(plinth.child.pid), why).toBe(false);
  }
}

test("off_the_window_is_not_visible", async ({ plinth }) => {
  const { settingsPage: settings } = plinth;
  const before = await resolution();
  await expectVisible(plinth, true);
  await expect(onThisPc(settings)).toBeChecked();

  await onThisPc(settings).click();
  await expect(onThisPc(settings)).not.toBeChecked();
  await expectStaysHidden(plinth, "turned off");
  // Plinth goes on, in the tray and in its settings.
  expect(await checkedInTray(plinth)).toEqual(["panel/"]);
  await expect(onThisPc(settings)).toBeEnabled();
  await shot(settings, "settings-panel-off");

  // Nothing that moves the panel or puts a template on it shows it.
  try {
    await setResolution(OTHER.width, OTHER.height);
    await expect(mainDisplay(settings, OTHER)).toHaveCount(1, DONE);
    await expectStaysHidden(plinth, "the displays changed");
  } finally {
    await setResolution(before.width, before.height);
  }
  await expect(mainDisplay(settings, before)).toHaveCount(1, DONE);
  await pick(settings, "Full screen");
  await expect(where(settings)).toHaveText(/^Full screen on /);
  await picker(settings).selectOption("builtin:desktop/");
  await expect.poll(() => shownTemplate(settings), DONE).toMatch(DESKTOP);
  await expectStaysHidden(plinth, "it has another place and another template");
  await expect(onThisPc(settings)).not.toBeChecked();
});

test("off_a_template_made_and_deleted_does_not_show_it", async ({ plinth }) => {
  const { settingsPage: settings, dir } = plinth;
  await onThisPc(settings).click();
  await expect(onThisPc(settings)).not.toBeChecked();
  await expectVisible(plinth, false);
  let library = await openLibrary(settings);
  await expect(library.getByText("Ready for the panel", { exact: true })).toHaveCount(1);

  await library.getByRole("button", { name: "New template", exact: true }).click();
  const asked = settings.getByRole("dialog");
  await asked.getByRole("textbox", { name: /^Title\b/ }).fill("Late Shift");
  await asked.getByRole("button", { name: "Create", exact: true }).click();
  await expect.poll(() => shownTemplate(settings), DONE).toBe("Late Shift");
  await expectStaysHidden(plinth, "one was made");

  // The folder goes to the Recycle Bin, and the panel, which is not there, to another one.
  library = await openLibrary(settings);
  const made = library.getByRole("listitem").filter({ hasText: "Late Shift" });
  await expect(made).toContainText("Ready for the panel");
  await made.getByRole("button", { name: /^Delete\b/ }).click();
  await settings.getByRole("dialog").getByRole("button", { name: /^Delete\b/ }).click();
  await expect(made).toHaveCount(0, { timeout: 15_000 });
  await expect(settings.getByRole("alert")).toHaveCount(0);
  await expect.poll(() => shownTemplate(settings), DONE).toMatch(DESKTOP);
  expect(existsSync(join(dir, "templates", "Late Shift"))).toBe(false);
  await expectStaysHidden(plinth, "it was deleted");

  await settings
    .getByRole("navigation", { name: "Sections", exact: true })
    .getByRole("button", { name: "Panel", exact: true })
    .click();
  await onThisPc(settings).click();
  await expectVisible(plinth, true);
  await expectTemplate(plinth, "desktop", DESKTOP);
});

test("it_is_still_off_after_a_restart", async ({ plinth }) => {
  await onThisPc(plinth.settingsPage).click();
  await expect(onThisPc(plinth.settingsPage)).not.toBeChecked();
  await expectVisible(plinth, false);

  const again = await plinth.restart();
  await expectStaysHidden(again, "it started off");
  await expect(onThisPc(again.settingsPage)).not.toBeChecked();
  expect(await checkedInTray(again)).toEqual(["panel/"]);

  // And on, it is still on after another one.
  await onThisPc(again.settingsPage).click();
  await expect(onThisPc(again.settingsPage)).toBeChecked();
  await expectVisible(again, true);
  const last = await again.restart();
  await expectVisible(last, true);
  await expect(onThisPc(last.settingsPage)).toBeChecked();
});

test("on_it_is_back_in_its_place", async ({ plinth }) => {
  const { settingsPage: settings } = plinth;
  const size = await resolution();
  const asWindow = await panelWindow(plinth);
  for (const [name, place] of [
    ["Window", asWindow],
    ["Full screen", { x: 0, y: 0, ...size }],
  ]) {
    if (!(await radio(settings, name).isChecked())) await pick(settings, name);
    await expectPanelAt(plinth, place);
    await onThisPc(settings).click();
    await expectVisible(plinth, false);
    await onThisPc(settings).click();
    await expect(onThisPc(settings)).toBeChecked();
    await expectVisible(plinth, true);
    await expectPanelAt(plinth, place);
  }
  // With what it had, drawn again.
  await expectTemplate(plinth, "panel", "panel/");

  // Off when Plinth starts, it has never been in view: it goes to its place all the same.
  await onThisPc(settings).click();
  await expectVisible(plinth, false);
  const again = await plinth.restart();
  await expectVisible(again, false);
  await onThisPc(again.settingsPage).click();
  await expectVisible(again, true);
  await expectPanelAt(again, { x: 0, y: 0, ...size });
  await expectTemplate(again, "panel", "panel/");
});

/** On which side of its page the sidebar of the panel `panel` is drawn, or nothing before it is. */
const sidebarSide = (panel) =>
  panel.evaluateAll(([drawn]) => {
    const [sidebar, area] = [".sidebar", ".page"].map((part) => drawn?.querySelector(part)?.getBoundingClientRect());
    if (sidebar === undefined || area === undefined) return null;
    return sidebar.left < area.left ? "left" : "right";
  });

test("the side of the sidebar changes on the panel and on the small one of the settings", async ({
  plinth: { page, settingsPage: settings },
}) => {
  const panels = { "the panel": page.locator(".panel"), "the small one": settings.locator(".panel-miniature .panel") };
  const expectBoth = async (side) => {
    for (const [name, panel] of Object.entries(panels)) {
      await expect.poll(() => sidebarSide(panel), { ...DONE, message: name }).toBe(side);
    }
  };
  await expectBoth("right");
  await expect(radio(settings, "Right")).toBeChecked();
  // The small one is of the same template.
  await expect(panels["the small one"].getByText("Chord", { exact: true })).toBeVisible();

  await pick(settings, "Left");
  await expectBoth("left");
  await expect(radio(settings, "Left")).toBeChecked();
  await shot(settings, "settings-sidebar-left");

  await pick(settings, "Right");
  await expectBoth("right");
});

test("another resolution is drawn in the map without touching anything", async ({
  plinth: { settingsPage: settings },
}) => {
  const before = await resolution();
  expect(before, "the display starts with another resolution").not.toEqual(OTHER);
  await expect(mainDisplay(settings, before)).toHaveCount(1);

  try {
    await setResolution(OTHER.width, OTHER.height);
    expect(await resolution()).toEqual(OTHER);

    const main = mainDisplay(settings, OTHER);
    await expect(main).toHaveCount(1, DONE);
    await expect(main.getByText(written(OTHER), { exact: true })).toBeVisible();
    await expect(main.getByRole("radio")).toBeChecked();
    await expect(mainDisplay(settings, before)).toHaveCount(0);
    await shot(settings, "settings-other-resolution");
  } finally {
    await setResolution(before.width, before.height);
  }

  // And back.
  await expect(mainDisplay(settings, before)).toHaveCount(1, DONE);
  await expect(mainDisplay(settings, OTHER)).toHaveCount(0);
});

/** The templates to choose from, over the settings. */
const picker = (settings) => settings.getByRole("combobox", { name: "Template", exact: true });

/** What the picker shows: the text of its chosen option. */
const shownTemplate = (settings) => picker(settings).evaluate((select) => select.selectedOptions[0]?.text);

/** The names of the templates of the group `name`, as they are listed. */
const listed = (settings, name) =>
  picker(settings)
    .locator(`optgroup[label="${name}"] option`)
    .evaluateAll((options) => options.map((option) => option.text));

/**
 * A button of the first page of each template, by its label. Plinth's own is in the language of Windows, and has no
 * `Games` on a computer with no games: this one is always there.
 */
const BUTTON = { panel: /^Chord$/, desktop: /^(Browser|Navegador)$/ };

/** Plinth's own by its title, which is in the language of Windows. */
const DESKTOP = /^Night Shift$/;

/** Until the panel and the small one of the settings show the template `name`, and the picker says `label`. */
async function expectTemplate({ page, settingsPage: settings }, name, label) {
  const other = name === "panel" ? "desktop" : "panel";
  for (const [where, panel] of [
    ["the panel", page.locator(".panel")],
    ["the small one", settings.locator(".panel-miniature .panel")],
  ]) {
    await expect(panel.getByText(BUTTON[name]), where).toBeVisible(DONE);
    await expect(panel.getByText(BUTTON[other]), where).toHaveCount(0);
  }
  const said = expect.poll(() => shownTemplate(settings), DONE);
  await (typeof label === "string" ? said.toBe(label) : said.toMatch(label));
}

test("another template goes to the panel, and is still there when Plinth starts again", async ({ plinth }) => {
  const { settingsPage: settings } = plinth;
  await expectTemplate(plinth, "panel", "panel/");
  expect(await listed(settings, "My templates")).toEqual(["panel/"]);
  expect(await listed(settings, "Built-in")).toContainEqual(expect.stringMatching(DESKTOP));

  await picker(settings).selectOption("builtin:desktop/");
  await expectTemplate(plinth, "desktop", DESKTOP);
  await expect(settings.getByRole("alert")).toHaveCount(0);
  await shot(settings, "settings-template");

  const again = await plinth.restart();
  await expectTemplate(again, "desktop", DESKTOP);

  // And the user's own comes back when it is chosen.
  await picker(again.settingsPage).selectOption({ label: "panel/" });
  await expectTemplate(again, "panel", "panel/");
});

test("a template that does not load is told in the settings, and the panel keeps its own", async ({ plinth }) => {
  const { page, settingsPage: settings, dir } = plinth;
  await expectTemplate(plinth, "panel", "panel/");
  // Copied with the settings open: it is listed once the window comes back to the front.
  writeFileSync(join(dir, "templates", "broken.yaml"), "pages: [");
  await settings.evaluate(() => void window.dispatchEvent(new Event("focus")));
  await expect.poll(() => listed(settings, "My templates"), DONE).toEqual(["broken (invalid)", "panel/"]);

  await picker(settings).selectOption({ label: "broken (invalid)" });
  await expect(settings.getByRole("alert")).toHaveText(/^broken did not load: ./, DONE);
  await expectTemplate(plinth, "panel", "panel/");
  // The panel is not covered with it.
  await expect(page.getByRole("alert")).toHaveCount(0);
  await shot(settings, "settings-template-refused");
});

/** The template checked in the tray's menu. */
const checkedInTray = async (plinth) =>
  (await plinth.trayTemplates()).filter(({ checked }) => checked).map(({ name }) => name);

test("the tray and the settings say the same of the templates", async ({ plinth }) => {
  const { settingsPage: settings, dir } = plinth;
  await expectTemplate(plinth, "panel", "panel/");
  expect(await checkedInTray(plinth)).toEqual(["panel/"]);

  // Picked in the settings, it is the one checked in the tray.
  await picker(settings).selectOption("builtin:desktop/");
  await expectTemplate(plinth, "desktop", DESKTOP);
  await expect.poll(() => checkedInTray(plinth), DONE).toEqual([expect.stringMatching(DESKTOP)]);

  // And picked in the tray, the one of the settings.
  plinth.pickInTray("template:panel/");
  await expectTemplate(plinth, "panel", "panel/");
  expect(await checkedInTray(plinth)).toEqual(["panel/"]);

  // A new one is listed once the tray reads them again, without coming back to the window.
  cpSync(TEMPLATE, join(dir, "templates", "second"), { recursive: true });
  plinth.pickInTray("reload-templates");
  await expect.poll(() => listed(settings, "My templates"), DONE).toEqual(["panel/", "second/"]);
  expect((await plinth.trayTemplates()).map(({ name }) => name)).toContain("second/");
});

/** Goes to the section of the templates, and gives it. */
async function openLibrary(settings) {
  await settings
    .getByRole("navigation", { name: "Sections", exact: true })
    .getByRole("button", { name: "Templates", exact: true })
    .click();
  const library = settings.getByRole("region", { name: "Templates", exact: true });
  await expect(library).toBeVisible();
  return library;
}

test("the_library_reloads_the_templates", async ({ plinth }) => {
  const { settingsPage: settings, dir } = plinth;
  await expectTemplate(plinth, "panel", "panel/");
  const library = await openLibrary(settings);
  const mine = library.getByRole("list", { name: "My templates", exact: true }).getByRole("listitem");
  await expect(mine).toHaveCount(1);
  await expect(mine).toContainText("On the panel");

  cpSync(TEMPLATE, join(dir, "templates", "second"), { recursive: true });
  const inTray = async () => (await plinth.trayTemplates()).map(({ name }) => name);
  expect(await inTray()).not.toContain("second/");
  await library.getByRole("button", { name: "Reload templates", exact: true }).click();
  await expect(mine).toHaveCount(2, DONE);
  await expect(mine.filter({ hasText: "second/" })).toHaveCount(1);
  // The window reads its list by itself when it comes to the front: the tray only when it is told to.
  await expect.poll(inTray, DONE).toContain("second/");
  await shot(settings, "settings-library");

  // The panel goes on with its template. The small one is in the section of the panel.
  await settings
    .getByRole("navigation", { name: "Sections", exact: true })
    .getByRole("button", { name: "Panel", exact: true })
    .click();
  await expectTemplate(plinth, "panel", "panel/");
});

test("the_import_opens_from_the_window", async ({ plinth }) => {
  const { settingsPage: settings, child, dir } = plinth;
  const library = await openLibrary(settings);
  const window = await settingsWindow(child.pid);
  const importPage = () =>
    settings
      .context()
      .browser()
      .contexts()
      .flatMap((context) => context.pages())
      .find((page) => page.url().endsWith("#import"));
  try {
    await toFront(window);
    await library.getByRole("button", { name: "Import Stream Deck profile…", exact: true }).click();
    const { hwnd } = await fileDialog(child.pid);
    await expect.poll(async () => (await dialogTexts(hwnd)).title, DONE).toBe("Import Stream Deck profile");
    // The settings are always on top: under them nobody would see it.
    expect(await isAbove(hwnd, window), "it is over the settings").toBe(true);

    // One that is no profile is enough to see that the window of the import opens on it.
    const profile = join(dir, "mine.streamDeckProfile");
    writeFileSync(profile, "no profile");
    await pickFile(hwnd, profile);
    await expect.poll(() => importPage() !== undefined, { ...DONE, message: "the window of the import" }).toBe(true);
    await expect(importPage().getByText(/mine\.streamDeckProfile/).first()).toBeVisible(DONE);
    await shot(importPage(), "settings-import");
  } finally {
    // The dialog before Plinth, which does not end with one open.
    await closeDialogs(child.pid).catch(() => {});
  }
});

test("a full-screen panel fills its display again when the resolution changes", async ({ plinth }) => {
  const { settingsPage: settings } = plinth;
  const before = await resolution();
  await pick(settings, "Full screen");
  await expectPanelAt(plinth, { x: 0, y: 0, ...before });

  try {
    await setResolution(OTHER.width, OTHER.height);
    await expectPanelAt(plinth, { x: 0, y: 0, ...OTHER });
    await expect(mainDisplay(settings, OTHER)).toHaveCount(1, DONE);
    await expect(where(settings)).toContainText("Full screen on ");
  } finally {
    await setResolution(before.width, before.height);
  }
  await expectPanelAt(plinth, { x: 0, y: 0, ...before });
});

/** A template of one page with nine keys in a row: in the window they only fit with `Small` keys. */
const NINE = `schema_version: "1"
metadata: { game: "Test", version: "1", author: "test" }
pages:
  - id: main
    components:
${Array.from({ length: 9 }, (_, col) => `      - { id: k${col}, position: { row: 0, col: ${col} }, keys: "m", label: "K${col}" }`).join("\n")}
sidebar: { default_side: right, components: [] }
`;

/** The sides of the keys of the page, in CSS pixels, each size once. */
const keySides = (page) =>
  page
    .locator(".page .plinth-button")
    .evaluateAll((keys) => [
      ...new Set(
        keys.map((key) => key.getBoundingClientRect()).map(({ width, height }) => `${Math.round(width)} × ${Math.round(height)}`),
      ),
    ]);

/** How much the content of each part of the settings window is larger than its box: nothing when none scrolls. */
const scrolling = (settings) =>
  settings.evaluate(() =>
    ["html", "main.settings-window", ".settings-window__body", ".settings-window__map", ".settings-window__options"]
      .map((selector) => [selector, document.querySelector(selector)])
      .filter(([, part]) => part.scrollHeight > part.clientHeight || part.scrollWidth > part.clientWidth)
      .map(([selector]) => selector),
  );

/** Displays with room for a window taller than the one that opens, the tallest first: twelve problems take 1028 px of page. */
const TALL = [
  { width: 1600, height: 1200 },
  { width: 1920, height: 1080 },
  { width: 1280, height: 1024 },
  { width: 1280, height: 960 },
];

/** Gives the main display the first resolution of `TALL` it has. */
async function setTallResolution() {
  for (const { width, height } of TALL) {
    const done = await setResolution(width, height).then(
      () => true,
      () => false,
    );
    if (done) return;
  }
  throw new Error("The display has no resolution as tall as this needs.");
}

/**
 * A template with `count` buttons, each with a text too dark for its key, which its icon and its
 * sublabel take too: six contrast problems each.
 */
const dim = (count) => `schema_version: "1"
metadata: { game: "Test", version: "1", author: "test" }
pages:
  - id: main
    components:
${Array.from({ length: count }, (_, col) => `      - { id: dim_${col}, position: { row: 0, col: ${col} }, keys: "m", label: "D${col}", style: { color.button.text.rest: "#222230" } }`).join("\n")}
sidebar: { default_side: right, components: [] }
`;

/** What `Template check` lists. */
const problems = (settings) => settings.locator(".settings-window__options .import-view__notes li");

test("the settings grow until nothing in them scrolls, and never out of the display", async () => {
  const before = await resolution();
  let plinth;
  try {
    await setTallResolution();
    plinth = await startPlinth({
      template: TEMPLATE,
      settings: true,
      files: { "templates/dim.yaml": dim(1), "templates/dimmer.yaml": dim(5) },
    });
    const { settingsPage: settings } = plinth;
    // What is under the name of each setting takes more than the 1040 it opens with: it grows across, from its middle.
    const opened = await atRest(plinth);
    expect(opened.inner.width).toBeGreaterThan(1040);
    expect(opened.inner.width).toBeLessThan(opened.room.width);
    expect(opened.out).toBeLessThanOrEqual(1);
    const across = await settings.evaluate(() => screen.availLeft + screen.availWidth / 2);
    expect(Math.abs(opened.middle.x - across)).toBeLessThanOrEqual(2);

    await picker(settings).selectOption({ label: "dim" });
    await expect(problems(settings)).toHaveCount(6, DONE);
    await expect.poll(async () => (await inner(settings)).height, DONE).toBeGreaterThan(opened.inner.height);
    await expect.poll(() => scrolling(settings), DONE).toEqual([]);
    const taller = await atRest(plinth);
    expect(taller.out).toBeLessThanOrEqual(1);
    // It never gets smaller: with the sections, the lists and the dialogs, and back.
    const menu = settings.locator(".settings-window__menu button");
    let last = taller.inner;
    for (const section of [2, 1, 3, 4, 0]) {
      await menu.nth(section).click();
      const { inner: now, out } = await atRest(plinth);
      expect(now.width).toBeGreaterThanOrEqual(last.width);
      expect(now.height).toBeGreaterThanOrEqual(last.height);
      expect(out).toBeLessThanOrEqual(1);
      last = now;
    }
    await shot(settings, "settings-grown");

    // More than any display holds: it takes the height there is, and what is left scrolls.
    // Another one picked while the last is being answered is not taken.
    await expect(picker(settings)).not.toHaveAttribute("aria-busy", "true", DONE);
    await picker(settings).selectOption({ label: "dimmer" });
    await expect.poll(() => shownTemplate(settings), DONE).toBe("dimmer");
    await expect(settings.getByRole("alert")).toHaveCount(0);
    await expect(problems(settings)).toHaveCount(30, DONE);
    const missing = async () => {
      const { height, frame, room } = await heights(plinth);
      return Math.abs(room - frame - height);
    };
    await expect.poll(missing, DONE).toBeLessThanOrEqual(1);
    expect(await scrolling(settings)).toEqual([".settings-window__options"]);
    expect((await atRest(plinth)).out).toBeLessThanOrEqual(1);
    await shot(settings, "settings-grown-most");
  } finally {
    await plinth?.stop();
    await setResolution(before.width, before.height);
  }
});

test("the settings open as tall as their template needs, and keep the size the user gives them", async () => {
  const before = await resolution();
  let plinth;
  try {
    await setTallResolution();
    plinth = await startPlinth({
      template: TEMPLATE,
      settings: true,
      files: { "templates/dim.yaml": dim(1), "templates/dimmer.yaml": dim(2) },
      prefs: { last_template: "dim.yaml" },
    });
    const { settingsPage: settings } = plinth;
    await expect(problems(settings)).toHaveCount(6, DONE);
    await expect.poll(() => scrolling(settings), DONE).toEqual([]);
    expect((await inner(settings)).height).toBeGreaterThan(660);

    const hwnd = await settingsWindow(plinth.child.pid);
    const { width } = await windowSize(hwnd);
    await resize(hwnd, width, 700);
    await expect.poll(async () => (await windowSize(hwnd)).height, DONE).toBe(700);
    await expect(picker(settings)).not.toHaveAttribute("aria-busy", "true", DONE);
    await picker(settings).selectOption({ label: "dimmer" });
    await expect(problems(settings)).toHaveCount(12, DONE);
    // The page has asked for more by now: it does as soon as they are there.
    await expect.poll(() => scrolling(settings), DONE).toEqual([".settings-window__options"]);
    expect(await windowSize(hwnd)).toMatchObject({ width, height: 700 });
    // Nor with another section, whatever it needs.
    for (const section of [2, 1, 3, 4, 0]) {
      await settings.locator(".settings-window__menu button").nth(section).click();
      await atRest(plinth);
      expect(await windowSize(hwnd)).toMatchObject({ width, height: 700 });
    }

    // Closed and opened again, it is another one: it grows as the first time.
    const again = await plinth.restart();
    await expect(problems(again.settingsPage)).toHaveCount(12, DONE);
    // With room for more: what does not scroll is for having all it needs.
    const { inner: whole, room } = await atRest(again);
    expect(whole.height, "the display has room for it").toBeLessThan(room.height);
    expect(await scrolling(again.settingsPage)).toEqual([]);
  } finally {
    await plinth?.stop();
    await setResolution(before.width, before.height);
  }
});

test("the settings are seen once they have their size, and not after a while for nothing", async ({ plinth }) => {
  const { child } = plinth;
  const waits = [];
  // A slow turn of the computer is not of the window: the shortest of three says it.
  for (let turn = 0; turn < 3; turn += 1) {
    await closeWindow(await settingsWindow(child.pid));
    await expect.poll(() => plinth.page.context().pages().some((one) => one.url().endsWith("#settings")), DONE).toBe(false);
    const all = await watchOpening(child.pid, "Plinth settings", () => plinth.pickInTray("settings"), 1_500);
    const shown = all.findIndex(({ visible }) => visible);
    expect(shown, "it is seen").toBeGreaterThan(-1);
    const { place } = all[shown];
    console.log(`the settings: seen ${all[shown].at - all[0].at} ms after there is a window, at ${place.width} × ${place.height}`);
    for (const later of all.slice(shown)) expect(later, "and nothing of it changes after it").toMatchObject({ visible: true, place });
    waits.push(all[shown].at - all[0].at);
  }
  // It waits a second for a page that never says its size.
  expect(Math.min(...waits)).toBeLessThan(1_000);
});

test("maximized the settings stay so, and restored they grow to what they need by then", async () => {
  const before = await resolution();
  let plinth;
  try {
    await setTallResolution();
    plinth = await startPlinth({ template: TEMPLATE, settings: true, files: { "templates/dim.yaml": dim(1) } });
    const { settingsPage: settings } = plinth;
    const opened = await atRest(plinth);
    const hwnd = await settingsWindow(plinth.child.pid);
    await maximize(hwnd);
    await atRest(plinth);
    const whole = await windowSize(hwnd);
    await picker(settings).selectOption({ label: "dim" });
    await expect(problems(settings)).toHaveCount(6, DONE);
    await settings.locator(".settings-window__menu button").nth(2).click();
    await atRest(plinth);
    await settings.locator(".settings-window__menu button").nth(0).click();
    await atRest(plinth);
    expect(await windowSize(hwnd)).toEqual(whole);

    await maximize(hwnd, false);
    await expect.poll(async () => (await inner(settings)).height, DONE).toBeGreaterThan(opened.inner.height);
    const restored = await atRest(plinth);
    expect(await scrolling(settings)).toEqual([]);
    expect(restored.out).toBeLessThanOrEqual(1);
    expect(Math.abs(restored.middle.x - opened.middle.x)).toBeLessThanOrEqual(2);

    // One the user sized is restored as it was, and stays.
    await resize(hwnd, 1000, 700);
    await expect.poll(async () => (await windowSize(hwnd)).height, DONE).toBe(700);
    const theirs = await windowSize(hwnd);
    await maximize(hwnd);
    await atRest(plinth);
    await maximize(hwnd, false);
    await atRest(plinth);
    expect(await windowSize(hwnd)).toEqual(theirs);
  } finally {
    await plinth?.stop();
    await setResolution(before.width, before.height);
  }
});

test("what is chosen in a list with the real mouse makes the settings grow", async () => {
  const before = await resolution();
  let plinth;
  try {
    await setTallResolution();
    plinth = await startPlinth({ template: TEMPLATE, settings: true, language: "de-DE" });
    const { settingsPage: settings } = plinth;
    const opened = await atRest(plinth);
    const box = await settings.locator(".settings-window__language select").boundingBox();
    const [left, top, scale] = await settings.evaluate(() => [screenX, screenY, devicePixelRatio]);
    // `screenX` and `screenY` are of the page in WebView2, as `centerOf` takes them.
    await click(Math.round((left + box.x + box.width / 2) * scale), Math.round((top + box.y + box.height / 2) * scale));
    // The list is another window: the keys are real too. The first one with a P is the Portuguese, which takes more.
    const [P, ENTER] = [0x19, 0x1c];
    await chord(P);
    await chord(ENTER);
    await expect(settings.locator("html")).toHaveAttribute("lang", "pt-BR", DONE);
    // The mouse stays where it was: nothing else is pressed.
    await expect.poll(async () => (await inner(settings)).width, DONE).toBeGreaterThan(opened.inner.width);
    expect(await wrapped(settings)).toEqual([]);
  } finally {
    await plinth?.stop();
    await setResolution(before.width, before.height);
  }
});

test("what the settings need while they are dragged is given to them once they are dropped", async () => {
  const before = await resolution();
  let plinth;
  try {
    await setTallResolution();
    plinth = await startPlinth({ template: TEMPLATE, settings: true, files: { "templates/dim.yaml": dim(1) } });
    const { settingsPage: settings } = plinth;
    const opened = await atRest(plinth);
    const hwnd = await settingsWindow(plinth.child.pid);
    const { x, y } = await windowSize(hwnd);
    const from = await settings.evaluate(() => screenX);
    const dragged = drag(hwnd, { x: x + 60, y }, { hold: 6_000, ms: 5_000 });
    await settings.waitForFunction((left) => screenX > left + 40, from, DONE);
    await picker(settings).selectOption({ label: "dim" });
    await expect(problems(settings), "with the button still down").toHaveCount(6, { timeout: 4_000 });
    const { strayed, after } = await dragged;
    expect(strayed, "it stays as it is in the hand").toBe(false);
    expect(after, "it grows once it is dropped").not.toBeNull();
    expect((await atRest(plinth)).inner.height).toBeGreaterThan(opened.inner.height);
    expect(await scrolling(settings)).toEqual([]);
  } finally {
    await plinth?.stop();
    await setResolution(before.width, before.height);
  }
});

/** The line under `Key size` that says which fit. */
const keySizeLine = (settings) => settings.locator("#key-size-hint");

test("a template too wide for the keys chosen opens, and gets them where they fit", async () => {
  const plinth = await startPlinth({
    template: TEMPLATE,
    settings: true,
    files: { "templates/nine.yaml": NINE },
    prefs: { key_size: "large", last_template: "nine.yaml" },
  });
  try {
    const { page, settingsPage: settings, dir } = plinth;
    const before = await resolution();
    await expectPanelAt(plinth, await panelWindow(plinth));
    await expect(page.locator(".page .plinth-button")).toHaveCount(9);
    await expect(page.getByRole("alert")).toHaveCount(0);
    await expect.poll(() => shownTemplate(settings), DONE).toBe("nine");
    // With `Fill screen` the chosen size is shown, and cannot be changed.
    await expect(radio(settings, "Fill screen")).toBeChecked();
    await expect(radio(settings, "Large")).toBeChecked();
    await expect(radio(settings, "Large")).toBeDisabled();
    expect(await scrolling(settings)).toEqual([]);
    await shot(settings, "settings-key-size-fill");

    await pick(settings, "Fixed keys");
    await expect.poll(() => keySides(page), DONE).toEqual(["64 × 64"]);
    await expect(radio(settings, "Small")).toBeChecked();
    await expect(keySizeLine(settings)).toHaveText("Only Small fits here. Large returns where it fits");
    await expect(radio(settings, "Small")).toBeEnabled();
    await expect(radio(settings, "Medium")).toBeDisabled();
    await expect(radio(settings, "Large")).toBeDisabled();
    await expect(settings.getByRole("alert")).toHaveCount(0);
    expect(await scrolling(settings)).toEqual([]);
    await shot(settings, "settings-key-size-fixed");

    try {
      await setResolution(OTHER.width, OTHER.height);
      await expect(mainDisplay(settings, OTHER)).toHaveCount(1, DONE);
      await pick(settings, "Full screen");
      await expectPanelAt(plinth, { x: 0, y: 0, ...OTHER });
      await expect.poll(() => keySides(page), DONE).toEqual(["96 × 96"]);
      await expect(radio(settings, "Large")).toBeChecked();
      await expect(keySizeLine(settings)).toHaveText("The size of every key");
      // What was chosen is what is saved, all along.
      const savedKeySize = () => JSON.parse(readFileSync(join(dir, "prefs.json"), "utf8")).key_size;
      expect(savedKeySize()).toBe("large");

      // Back in the window, the one in use is picked: it is the chosen one from then on.
      await pick(settings, "Window");
      await expect(keySizeLine(settings)).toHaveText("Only Small fits here. Large returns where it fits", DONE);
      await expect(radio(settings, "Small")).toBeChecked();
      await pick(settings, "Small");
      await expect(keySizeLine(settings)).toHaveText("Only Small fits here", DONE);
      await expect.poll(savedKeySize, DONE).toBe("small");
      expect(await scrolling(settings)).toEqual([]);
      await shot(settings, "settings-key-size-kept");

      await pick(settings, "Full screen");
      await expectPanelAt(plinth, { x: 0, y: 0, ...OTHER });
      await expect(keySizeLine(settings)).toHaveText("The size of every key", DONE);
      await expect(radio(settings, "Small")).toBeChecked();
      await expect.poll(() => keySides(page), DONE).toEqual(["64 × 64"]);
      expect(savedKeySize()).toBe("small");
    } finally {
      await setResolution(before.width, before.height);
    }
  } finally {
    await plinth.stop();
  }
});

/** The setting of the language: its name ends with `Language` whatever the one Plinth speaks. */
const language = (settings) => settings.getByRole("combobox", { name: /\bLanguage$/ });

/** Writes down from the start of the page what language it says and how the setting of the language is painted. */
const watchLanguage = () => {
  const seen = { langs: [], texts: [] };
  window.languageSeen = seen;
  const look = () => {
    const root = document.getElementById("root");
    if (root === null || root.childNodes.length === 0) return;
    const { lang } = document.documentElement;
    if (seen.langs.at(-1) !== lang) seen.langs.push(lang);
    for (const select of document.querySelectorAll("select")) {
      const name = select.labels?.[0]?.textContent ?? select.getAttribute("aria-label") ?? "";
      const text = `${name} ${select.options[0]?.text ?? ""}`;
      if (/Language/.test(text) && seen.texts.at(-1) !== text) seen.texts.push(text);
    }
  };
  new MutationObserver(look).observe(document, { childList: true, subtree: true, characterData: true, attributes: true });
  const everyFrame = () => {
    look();
    requestAnimationFrame(everyFrame);
  };
  requestAnimationFrame(everyFrame);
};

/**
 * Until all of Plinth speaks: `tag` in its windows, `title` in the dialog that is on the panel, `button` on a button
 * of its template, which says it in both, and `quit` in the tray.
 */
async function expectSpeaks(plinth, { tag, title, button, quit }) {
  for (const window of [plinth.page, plinth.settingsPage]) {
    await expect(window.locator("html")).toHaveAttribute("lang", tag, DONE);
  }
  await expect(plinth.page.getByRole("alertdialog")).toHaveAccessibleName(title, DONE);
  await expect(plinth.page.locator(".page").getByRole("button", { name: button, exact: true })).toBeVisible(DONE);
  await expect.poll(async () => (await plinth.trayItems()).quit, { ...DONE, message: "Quit in the tray" }).toBe(quit);
}

const IN_SPANISH = { tag: "es", title: "¿Salir de Plinth?", button: "Tecla", quit: "Salir" };
const IN_ENGLISH = { tag: "en", title: "Quit Plinth?", button: "Key", quit: "Quit" };

test("Plinth speaks the language of Windows from the first moment, and the one chosen at once and from then on", async () => {
  const plinth = await startPlinth({ template: TEMPLATE, settings: true, language: "es-ES" });
  const askToQuit = ({ page }) => page.locator(".sidebar").getByRole("button", { name: "Quit", exact: true }).click();
  const savedLanguage = () => JSON.parse(readFileSync(join(plinth.dir, "prefs.json"), "utf8")).language ?? null;
  try {
    const { page, settingsPage: settings } = plinth;
    await test.step("no window is painted in English first", async () => {
      await settings.addInitScript(watchLanguage);
      await settings.reload();
      await settings.waitForSelector("main.settings-window .display-map", { timeout: 20_000 });
      await expect(language(settings)).toHaveAccessibleName("Idioma · Language");
      const seen = await settings.evaluate(() => window.languageSeen);
      expect(seen.langs, "the language of the page once there is something in it").toEqual(["es"]);
      expect(seen.texts.length).toBeGreaterThan(0);
      expect(seen.texts.filter((text) => !text.includes("Idioma") || text.includes("System default"))).toEqual([]);
      await shot(settings, "settings-spanish");
    });

    await test.step("the panel and the tray speak it", async () => {
      await askToQuit(plinth);
      await expectSpeaks(plinth, IN_SPANISH);
      await expect(page.getByRole("alertdialog").getByRole("button")).toHaveText(["Cancelar", "Salir"]);
      await shot(page, "quit-spanish");
    });

    await test.step("another one changes everything, with the dialog still there", async () => {
      await language(settings).selectOption({ label: "English" });
      await expectSpeaks(plinth, IN_ENGLISH);
      expect(await settingsWindow(plinth.child.pid, "Plinth settings"), "the title of the window").not.toBe("0");
      await expect(settings.getByRole("alert")).toHaveCount(0);
      expect(savedLanguage()).toBe("en");

      await language(settings).selectOption({ label: "Español" });
      await expectSpeaks(plinth, IN_SPANISH);
      expect(savedLanguage()).toBe("es");
      await expect(settingsWindow(plinth.child.pid, "Plinth settings")).rejects.toThrow();
    });

    await test.step("it is remembered, though Windows has another", async () => {
      await language(settings).selectOption({ label: "English" });
      await expectSpeaks(plinth, IN_ENGLISH);
      const again = await plinth.restart();
      await expect(again.page.getByRole("alertdialog")).toHaveCount(0);
      await askToQuit(again);
      await expectSpeaks(again, IN_ENGLISH);
      await expect
        .poll(() => language(again.settingsPage).evaluate((select) => select.selectedOptions[0]?.text), DONE)
        .toBe("English");

      // And the one of Windows is a choice too.
      await language(again.settingsPage).selectOption({ index: 0 });
      await expectSpeaks(again, IN_SPANISH);
      expect(savedLanguage()).toBeNull();
    });

    await test.step("with none chosen, another language of Windows is followed once Plinth opens again", async () => {
      const again = await plinth.restart(undefined, { language: "en-GB,es-ES" });
      await askToQuit(again);
      await expectSpeaks(again, IN_ENGLISH);
      expect(savedLanguage()).toBeNull();
    });
  } finally {
    await plinth.stop();
  }
});

/** The ten languages of Plinth, each by its tag and as those who speak it call it. */
const TEN = [
  ["en", "English"],
  ["es", "Español"],
  ["pt-BR", "Português (Brasil)"],
  ["fr", "Français"],
  ["de", "Deutsch"],
  ["pl", "Polski"],
  ["ru", "Русский"],
  ["zh-Hans", "简体中文"],
  ["ja", "日本語"],
  ["ko", "한국어"],
];

test("the setting offers the language of Windows and the ten, each in its own", async ({ plinth }) => {
  const { settingsPage: settings } = plinth;
  const choices = () =>
    language(settings).evaluate((select) => [...select.options].map(({ value, text }) => [value, text]));
  await expect(settings.locator("html")).toHaveAttribute("lang", "en");
  await expect.poll(choices, DONE).toEqual([["", "System default (English)"], ...TEN]);
  await expect(language(settings)).toHaveValue("");
  await shot(settings, "settings-languages");
});

/** A template that says no language, with a number that has decimals. */
const MEMORY = `schema_version: "1.0"
metadata: { game: "Desktop", version: "real-panel", author: "plinth" }
pages:
  - id: main
    components:
      - { id: memory, position: { row: 0, col: 0 }, label: "{value} GB", show: { source: system.memory, params: { unit: gb } } }
sidebar: { default_side: right, components: [] }
`;

test("the numbers of a template that says no language are written as Plinth does from the start", async () => {
  const plinth = await startPlinth({
    template: TEMPLATE,
    files: { "templates/memory.yaml": MEMORY },
    prefs: { last_template: "memory.yaml" },
    settings: true,
    language: "es-ES",
  });
  try {
    const { page, settingsPage: settings } = plinth;
    const memory = page.locator(".page").getByText(/GB$/);
    // Before anything is chosen: the panel is told its language as it opens.
    await expect(memory).toHaveText(/^\d+,\d GB$/, DONE);
    await shot(page, "numbers-spanish");

    await language(settings).selectOption({ label: "English" });
    await expect(memory).toHaveText(/^\d+\.\d GB$/, DONE);
  } finally {
    await plinth.stop();
  }
});

/** What Plinth says on the tray's menu, on the title of its settings and on the dialog to choose a program. */
const SAID = {
  es: {
    submenu: "Plantillas",
    locked: "Panel bloqueado: desbloquéalo para cambiar de plantilla",
    lines: [
      "Incluidas",
      "Mis plantillas",
      "Importar perfil de Stream Deck…",
      "Recargar plantillas",
      "Abrir la carpeta de plantillas",
    ],
    invalid: "broken (no válida)",
    items: { settings: "Ajustes…", quit: "Salir" },
    title: "Ajustes de Plinth",
    dialog: "Elige un programa",
  },
  en: {
    submenu: "Templates",
    locked: "Panel locked: unlock it to change template",
    lines: [
      "Built-in",
      "My templates",
      "Import Stream Deck profile…",
      "Reload templates",
      "Open templates folder",
    ],
    invalid: "broken (invalid)",
    items: { settings: "Settings…", quit: "Quit" },
    title: "Plinth settings",
    dialog: "Choose a program",
  },
};

test("the tray, the titles and the dialogs are in the language of Plinth, and the buttons of Windows in its own", async () => {
  const plinth = await startPlinth({
    template: TEMPLATE,
    files: { "templates/broken.yaml": "pages: [" },
    settings: true,
    language: "es-ES",
  });
  const { page, settingsPage: settings, child } = plinth;

  /** Until the whole menu is in what `said` has, with the line of a locked panel or without it. */
  const expectMenu = async (said, locked) => {
    await expect
      .poll(
        async () => {
          const names = (await plinth.trayTemplates()).map(({ name }) => name);
          const texts = await plinth.traySubmenu();
          return { invalid: names.includes(said.invalid), texts: texts.filter((text) => !names.includes(text)) };
        },
        { ...DONE, message: "the menu of the templates" },
      )
      .toEqual({ invalid: true, texts: [said.submenu, ...(locked ? [said.locked] : []), ...said.lines] });
    expect(await plinth.trayItems()).toEqual(said.items);
  };

  /** Asks for the dialog to choose a program, and gives what it says of itself once it has the title `title`. */
  const openDialog = async (title) => {
    const window = await settingsWindow(child.pid, title.settings);
    await toFront(window);
    // By its place, whatever language the settings are in.
    await settings.locator(".settings-window__add .settings-window__buttons button").first().click();
    const { hwnd } = await fileDialog(child.pid);
    await expect.poll(async () => (await dialogTexts(hwnd)).title, { ...DONE, message: "its title" }).toBe(title.dialog);
    const texts = await dialogTexts(hwnd);
    await closeWindow(hwnd);
    return texts;
  };
  const titles = ({ title, dialog }) => ({ settings: title, dialog });

  try {
    await test.step("in Spanish, as Windows says", async () => {
      await expectMenu(SAID.es, false);
      // The settings list the templates with the names of the tray.
      await expect
        .poll(() => settings.locator("select option").evaluateAll((all) => all.map((one) => one.text)), DONE)
        .toContain(SAID.es.invalid);
      expect(await settingsWindow(child.pid, SAID.es.title), "the title of the settings").not.toBe("0");
    });

    // The templates have their section between the panel and the buttons now, so this is the fourth.
    await settings.locator(".settings-window__menu-item").nth(3).click();
    await settings.locator(".settings-window__applications > .settings-window__buttons button").click();
    const spanish = await test.step("the dialog too", () => openDialog(titles(SAID.es)));

    await test.step("a locked panel says why in it", async () => {
      await page.locator(".sidebar button").first().click();
      await expectMenu(SAID.es, true);
    });

    await test.step("in another one once it is chosen, with the menu there is", async () => {
      await settings.evaluate(() => window.__TAURI_INTERNALS__.invoke("set_language", { tag: "en" }));
      await expectMenu(SAID.en, true);
      const english = await openDialog(titles(SAID.en));
      expect(english.accept, "the button of Windows").not.toBe("");
      expect(spanish.accept, "the button of Windows, with Plinth in Spanish").toBe(english.accept);
    });

    await test.step("off this computer the panel is unlocked, and the menu says so at once", async () => {
      const show = (on) => settings.evaluate((on) => window.__TAURI_INTERNALS__.invoke("set_panel_on_screen", { on }), on);
      await show(false);
      await expectMenu(SAID.en, false);
      await show(true);
      await expectMenu(SAID.en, false);
    });
  } finally {
    // The dialogs before Plinth, which does not end with one open.
    await closeDialogs(child.pid).catch(() => {});
    await plinth.stop();
  }
});

test("a notice on the panel stays, and in the language it came in, when another one is chosen", async () => {
  const plinth = await startPlinth({
    template: TEMPLATE,
    launchers: { launchers: [{ name: "music", target: "no-such-plinth.exe" }] }, // a program no computer has
    settings: true,
    language: "es-ES",
  });
  try {
    const { page, settingsPage: settings } = plinth;
    await page.getByRole("button", { name: "Music", exact: true }).click();
    const notice = page.getByRole("alert");
    const title = notice.locator(".error-strip__title");
    const reason = notice.locator(".error-strip__reason");
    await expect(title).toHaveText("«Music» no funcionó", DONE);
    // The words in the middle are Windows', in its own language.
    await expect(reason).toHaveText(/^No se pudo abrir music: .+ \(0x80070002\)$/);
    const told = await reason.textContent();

    await language(settings).selectOption({ label: "English" });

    // The key of the template says when the panel is already in the new one.
    await expect(page.locator(".page").getByRole("button", { name: "Key", exact: true })).toBeVisible(DONE);
    await expect(title).toHaveText("«Music» no funcionó");
    await expect(reason).toHaveText(told);
    await shot(page, "notice-kept");
  } finally {
    await plinth.stop();
  }
});

test("a template that cannot be on the panel is told in Spanish, in the settings and on the panel", async () => {
  const plinth = await startPlinth({
    template: TEMPLATE,
    files: { "templates/broken.yaml": "pages: [" },
    settings: true,
    language: "es-ES",
  });
  try {
    const { page, settingsPage: settings, dir } = plinth;
    const foot = settings.getByRole("alert");
    // By its key: what is listed is in Spanish too.
    const pick = (key) => settings.locator(".settings-window__template select").selectOption(key);
    await expect.poll(() => settings.locator('option[value="broken.yaml"]').count(), DONE).toBe(1);

    await pick("broken.yaml");
    await expect(foot).toHaveText(/^broken no se cargó: .+ \(invalid YAML: .+\)$/, DONE);

    // Picked in the tray, it is told on the panel.
    plinth.pickInTray("template:broken.yaml");
    const card = page.getByRole("alert");
    await expect(card).toContainText("broken no se cargó", DONE);
    await card.getByRole("button", { name: "Cerrar", exact: true }).click();

    // Taken away after it was listed.
    rmSync(join(dir, "templates", "broken.yaml"));
    await pick("broken.yaml");
    await expect(foot).toHaveText("broken ya no está en su carpeta", DONE);
    await shot(settings, "settings-gone-spanish");
  } finally {
    await plinth.stop();
  }
});

/** The lock is in a folder whose way out is a page with a launcher alone: without it, all of that goes. */
const LOCK_IN_TOOLS = `schema_version: "1.0"
metadata: { game: "Demo", version: "1", author: "plinth" }
pages:
  - id: main
    components:
      - { id: map, position: { row: 0, col: 0 }, keys: "m", label: "Map" }
      - { id: tools, position: { row: 0, col: 1 }, action: "app.open_folder:tools", label: "Tools" }
  - id: apps
    components:
      - { id: notes, position: { row: 0, col: 0 }, action: "app.launch:notes", label: "Notes" }
folders:
  - id: tools
    after_press: stay
    pages:
      - id: first
        components:
          - { id: lock, position: { row: 0, col: 0 }, action: "app.toggle_lock", label: "Lock" }
          - { id: out, position: { row: 0, col: 1 }, action: "app.go_to_page:apps", label: "Out" }
sidebar: { default_side: right, components: [] }
`;

test("a panel that loses its lock as the launchers are read again is unlocked, and it is said at once", async () => {
  const plinth = await startPlinth({
    template: TEMPLATE,
    files: { "templates/tools.yaml": LOCK_IN_TOOLS },
    launchers: { launchers: [{ name: "notes", target: "notepad.exe" }] },
    prefs: { last_template: "tools.yaml" },
    settings: true,
  });
  try {
    const { page, settingsPage: settings, dir } = plinth;
    const ask = (cmd, args) => page.evaluate(([cmd, args]) => window.__TAURI_INTERNALS__.invoke(cmd, args), [cmd, args]);
    const inTray = async () => [...new Set((await plinth.trayTemplates()).map(({ enabled }) => enabled))];
    const picker = settings.locator(".settings-window__template select");
    await ask("press", { componentId: "tools", viewKey: "root/main" });
    await ask("press", { componentId: "lock", viewKey: "tools/first" });
    await expect.poll(inTray, DONE).toEqual([false]);
    await expect(picker).toBeDisabled(DONE);

    writeFileSync(join(dir, "launchers.json"), JSON.stringify({ launchers: [] }));
    plinth.pickInTray("reload-templates");

    await expect.poll(inTray, DONE).toEqual([true]);
    await expect(picker).toBeEnabled(DONE);
    const { view, locked } = await ask("render_state");
    expect([view.key, locked]).toEqual(["root/main", false]);
  } finally {
    await plinth.stop();
  }
});

/** The radar of the memory, which is never near 0 nor 100 %, with nothing that moves beside it. */
const METER = `schema_version: "1.0"
metadata: { name: "Meter", game: "Desktop", version: "1", author: "plinth" }
grid: { rows: 1, cols: 1 }
pages:
  - id: main
    components:
      - { id: memory, position: { row: 0, col: 0 }, keys: "m", label: "RAM", widget: { name: performance-meter, params: { measure: memory } } }
sidebar: { default_side: right, components: [] }
`;

test("a limit of Performance Meter, and turning it off, are seen on the panel at once and are there after a restart", async () => {
  // A number that this Plinth does not know, to see that it stays.
  const kept = { plugins: { "performance-meter": { settings: { gpu_warn: 50 } }, "my-clock": { off: true } } };
  const plinth = await startPlinth({
    template: TEMPLATE,
    files: { "templates/meter.yaml": METER, "plugins.json": JSON.stringify(kept) },
    prefs: { last_template: "meter.yaml" },
    settings: true,
    record: true,
  });
  /** The parts of the settings of the memory, as `plugins.e2e.ts` says they are. */
  const partsOf = (settings) => {
    const row = (name) => settings.getByRole("group", { name, exact: true });
    return { warn: row("Memory: warning at"), alarm: row("Memory: alarm at"), isOn: settings.locator(".settings-window__section").getByRole("checkbox") };
  };
  const goTo = (settings) => settings.locator(".settings-window__menu button").last().click();
  const write = async (row, number) => {
    await row.getByRole("spinbutton").fill(String(number));
    await row.getByRole("spinbutton").press("Enter");
    await expect(row.getByRole("spinbutton")).toHaveValue(String(number));
  };
  /** What the key shows, by its name, its number and its colour. */
  const keyOf = (page) => page.locator(".plinth-button", { has: page.locator(".plinth-button__label", { hasText: "RAM" }) });
  const colour = (page) => keyOf(page).evaluate((key) => getComputedStyle(key).backgroundColor);
  const NUMBER = /\d\s?%/;
  try {
    let { page, settingsPage: settings, dir } = plinth;
    await expect(keyOf(page)).toContainText(NUMBER, { ...DONE, useInnerText: true });
    await goTo(settings);
    let { warn, alarm, isOn } = partsOf(settings);
    await expect(isOn).toBeChecked(DONE);
    const calm = await colour(page);

    await write(warn, 10);
    await write(alarm, 11);
    // No computer has less than that in use.
    await expect.poll(() => colour(page), DONE).not.toBe(calm);
    await shot(page, "meter-alarm");
    await shot(settings, "settings-plugins");
    expect((await atRest(plinth)).out).toBeLessThanOrEqual(1);

    await isOn.click();
    await expect(keyOf(page)).not.toContainText(NUMBER, { ...DONE, useInnerText: true });
    await expect(keyOf(page)).toContainText("RAM", { useInnerText: true });
    await expect.poll(() => colour(page), DONE).toBe(calm);
    await shot(page, "meter-off");

    const again = await plinth.restart();
    ({ page, settingsPage: settings } = again);
    await goTo(settings);
    ({ warn, alarm, isOn } = partsOf(settings));
    await expect(isOn).not.toBeChecked(DONE);
    await expect(warn.getByRole("spinbutton")).toHaveValue("10");
    await expect(alarm.getByRole("spinbutton")).toHaveValue("11");
    await expect(keyOf(page)).not.toContainText(NUMBER, { useInnerText: true });
    await isOn.click();
    await expect(keyOf(page)).toContainText(NUMBER, { ...DONE, useInnerText: true });
    await expect.poll(() => colour(page), DONE).not.toBe(calm);

    const now = JSON.parse(readFileSync(join(dir, "plugins.json"), "utf8"));
    expect(now.plugins["my-clock"]).toEqual({ off: true });
    expect(now.plugins["performance-meter"]).toEqual({ settings: { gpu_warn: 50, memory_warn: 10, memory_alarm: 11 } });
  } finally {
    await plinth.stop();
  }
});

test("a number held as the settings close is the one that is kept", async () => {
  const plinth = await startPlinth({
    template: TEMPLATE,
    files: { "templates/meter.yaml": METER },
    prefs: { last_template: "meter.yaml" },
    settings: true,
    record: true,
  });
  const warnOf = (settings) => settings.getByRole("group", { name: "Memory: warning at", exact: true }).getByRole("spinbutton");
  const goTo = (settings) => settings.locator(".settings-window__menu button").last().click();
  const kept = (dir) => {
    const file = join(dir, "plugins.json");
    return existsSync(file) ? JSON.parse(readFileSync(file, "utf8")).plugins["performance-meter"]?.settings?.memory_warn : undefined;
  };
  try {
    const { settingsPage: settings, dir, child } = plinth;
    await goTo(settings);
    await expect(warnOf(settings)).toHaveValue("85", DONE);
    const less = settings.getByRole("group", { name: "Memory: warning at", exact: true }).getByRole("button").first();
    await less.hover();
    await settings.mouse.down();
    // It goes on by itself, and nothing is kept while it does.
    await expect.poll(async () => Number(await warnOf(settings).inputValue()), DONE).toBeLessThan(80);
    expect(kept(dir)).toBeUndefined();
    await closeWindow(await settingsWindow(child.pid));
    await expect.poll(() => kept(dir) ?? 85, DONE).toBeLessThan(80);
    const value = kept(dir);

    // And that is the one there is from then on.
    const again = await plinth.restart();
    await goTo(again.settingsPage);
    await expect(warnOf(again.settingsPage)).toHaveValue(String(value), DONE);
  } finally {
    await plinth.stop();
  }
});

test("a number held as Plinth ends is the one that is kept", async () => {
  const plinth = await startPlinth({
    template: TEMPLATE,
    files: { "templates/meter.yaml": METER },
    prefs: { last_template: "meter.yaml" },
    settings: true,
    record: true,
  });
  const warnOf = (settings) => settings.getByRole("group", { name: "Memory: warning at", exact: true }).getByRole("spinbutton");
  const goTo = (settings) => settings.locator(".settings-window__menu button").last().click();
  const kept = (dir) => {
    const file = join(dir, "plugins.json");
    return existsSync(file) ? JSON.parse(readFileSync(file, "utf8")).plugins["performance-meter"]?.settings?.memory_warn : undefined;
  };
  try {
    const { settingsPage: settings, dir, child } = plinth;
    await goTo(settings);
    await expect(warnOf(settings)).toHaveValue("85", DONE);
    const less = settings.getByRole("group", { name: "Memory: warning at", exact: true }).getByRole("button").first();
    await less.hover();
    await settings.mouse.down();
    // It goes on by itself, and nothing is kept while it does.
    await expect.poll(async () => Number(await warnOf(settings).inputValue()), DONE).toBeLessThan(80);
    expect(kept(dir)).toBeUndefined();
    // As Quit does in the tray: `follow_stdin`.
    const ended = new Promise((done) => child.once("exit", done));
    child.stdin.end();
    await ended;
    await expect.poll(() => kept(dir) ?? 85, DONE).toBeLessThan(80);
    const value = kept(dir);

    // And that is the one there is from then on.
    const again = await plinth.restart();
    await goTo(again.settingsPage);
    await expect(warnOf(again.settingsPage)).toHaveValue(String(value), DONE);
  } finally {
    await plinth.stop();
  }
});
