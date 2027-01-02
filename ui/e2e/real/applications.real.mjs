import { readFileSync, writeFileSync } from "node:fs";
import { basename, join } from "node:path";
import { setTimeout as pause } from "node:timers/promises";
import { fileURLToPath } from "node:url";

import { expect, test as base } from "@playwright/test";

import { centerOf, EXE, shot, startPlinth } from "./plinth.mjs";
import {
  altTab,
  between,
  click,
  clickTaskbar,
  closeDialogs,
  closeStart,
  closeWindow,
  fileDialog,
  glance,
  isAbove,
  isKeyDown,
  kill,
  notepadText,
  openCharmap,
  openFolder,
  openNotepad,
  openStart,
  pickFile,
  settingsWindow,
  showDesktop,
  swipe,
  toFront,
  touch,
  watchFront,
} from "./windows.mjs";

const folder = (path) => fileURLToPath(new URL(path, import.meta.url));

/** The one the user has chosen, and those the applications have. */
const MINE = folder("./mine");
const NOTES = folder("./notes");
const GLYPHS = folder("./glyphs");
/** The largest there is: over five megabytes of pictures. */
const NIEBLA = folder("../../../crates/plinth-tauri/tests/reference/niebla");
/** The one for an application, as whoever copies it to their templates has it. */
const CONTRABAND_DEV = folder("../../../crates/plinth-tauri/tests/reference/contraband-dev");

/** A button only that template has, by what it says. */
const MARKS = { mine: "Mine", notes: "Notes", glyphs: "Glyphs", niebla: "Map", dev: "Claude" };

/** How long an application has to be in front to count. */
const STEADY_MS = 500;
/**
 * How long to wait before saying that the panel did not change: a change takes `STEADY_MS` and what
 * it takes to load, so by then it would have been seen.
 */
const STILL_MS = 1_500;
/** The most a change may take, from when the window comes to the front. */
const CHANGE_MS = 2_000;
/** The limit of a change where how long it takes is not what is looked at. */
const CHANGED = { timeout: 5_000 };
/** The limit of what types, which takes well under a second to do. */
const TYPED = { timeout: 5_000 };
/** The virtual key of what `Hold` holds. */
const W = 0x57;

/** The template on the panel, by its mark. It needs no frame, so it works while the panel is hidden. */
const shown = (page) =>
  page.evaluate((marks) => {
    const texts = [...document.querySelectorAll(".panel button")].map((each) => each.textContent.trim());
    return Object.keys(marks)
      .filter((name) => texts.includes(marks[name]))
      .join("+");
  }, MARKS);

/** Looks at the template on the panel all the time, as `watchFront` does at the window in front. */
async function watchPanel(page) {
  const entries = [{ at: Date.now(), template: await shown(page) }];
  let stopped = false;
  let failed;
  const looking = (async () => {
    while (!stopped) {
      const template = await shown(page);
      if (template !== entries.at(-1).template) entries.push({ at: Date.now(), template });
      await pause(20);
    }
  })().catch((error) => (failed = error));
  const all = () => {
    if (failed) throw failed;
    return entries;
  };
  return {
    now: () => all().at(-1).template,
    /** Every template there was between those moments, without the instants with none or two. */
    seen: (from, to = Date.now()) => between(all(), from, to).filter(({ template }) => template in MARKS),
    stop: async () => {
      stopped = true;
      await looking;
    },
  };
}

/** `applications.json`, with a template for each program of `associations`. */
const applications = (associations) =>
  JSON.stringify({
    applications: Object.entries(associations).map(([program, template]) => ({ program, name: program, template })),
  });

/**
 * What opens the programs of a test and watches the window in front, `front`. All of it is closed even
 * if the test fails, and Plinth first: a loop still running would write in whatever is behind.
 */
const test = base.extend({
  // Playwright reads the first parameter: it has to be a pattern.
  desk: async ({}, use) => {
    const plinths = [];
    const programs = [];
    /** The processes that may have a dialog open. */
    const asking = new Set();
    const front = await watchFront();

    const watched = async (plinth) => {
      const panel = await watchPanel(plinth.page);
      plinths.push(panel.stop);
      const restart = async (meanwhile) => {
        await panel.stop();
        return watched(await plinth.restart(meanwhile));
      };
      return { ...plinth, panel, restart };
    };
    const program = (open) => async () => {
      const { pid, hwnd } = await open();
      let closed;
      const close = () => (closed ??= kill(pid));
      programs.push(close);
      return { hwnd, close };
    };

    try {
      await use({
        front,
        /** Plinth with the template `mine`, and the applications of `associations` with theirs. */
        plinth: async (associations, { files, templates = [NOTES, GLYPHS], ...options } = {}) => {
          const plinth = await startPlinth({
            template: MINE,
            templates,
            files: { ...files, "applications.json": applications(associations) },
            ...options,
          });
          plinths.push(plinth.stop);
          return watched(plinth);
        },
        notepad: program(openNotepad),
        charmap: program(openCharmap),
        folder: async () => {
          const hwnd = await openFolder();
          const close = () => closeWindow(hwnd);
          programs.push(close);
          return { hwnd, close };
        },
        /** The file dialog of `plinth` that `open` brings. */
        fileDialog: async ({ child }, open) => {
          asking.add(child.pid);
          await open();
          return fileDialog(child.pid);
        },
      });
    } finally {
      const failures = [];
      // The dialogs before Plinth, which does not end with one open.
      const dialogs = [...asking].map((pid) => () => closeDialogs(pid));
      for (const close of [...dialogs, ...plinths.reverse(), ...programs.reverse(), front.stop]) {
        await close().catch((error) => failures.push(error));
      }
      if (failures.length > 0) throw failures[0];
    }
  },
});

test.describe.configure({ timeout: 120_000 });

const button = (page, name) => page.getByRole("button", { name, exact: true });

/** A real click on the button `name`, once nothing moves on the panel. */
async function press(page, name) {
  await expect(page.locator(".page-slide")).toHaveCount(1);
  const { x, y } = await centerOf(page, name);
  await click(x, y);
}

/** The labels of the buttons that hold a key or run a loop. */
const active = (page) =>
  page.evaluate(() => [...document.querySelectorAll("button[data-active]")].map((each) => each.textContent.trim()));

/** Until the panel shows `template`. */
const expectShown = ({ panel }, template) => expect.poll(() => panel.now(), CHANGED).toBe(template);

/** From the moment `from`, and for `STILL_MS` more, the panel shows `template` and nothing else. */
async function expectStill({ page, panel }, template, from) {
  await pause(STILL_MS);
  expect(panel.seen(from).map((one) => one.template), "what the panel has shown").toEqual([template]);
  // It says nothing of it either: no question and no error.
  await expect(page.locator('[role="alert"], [role="alertdialog"], [role="dialog"]')).toHaveCount(0);
}

/** The window in front is `hwnd`. */
const expectInFront = (front, hwnd) => expect.poll(() => front.now().hwnd, "the window in front").toBe(hwnd);

/** Since `from` no window of Plinth has been in front, not even for an instant. */
const expectPlinthNeverInFront = (front, from) =>
  expect(
    front.seen(from).filter(({ program }) => [basename(EXE).toLowerCase(), "msedgewebview2.exe"].includes(program)),
    "windows of Plinth in front",
  ).toEqual([]);

/** The question of the panel about changing to the template `asked`. */
const question = (page, asked) => page.getByRole("alertdialog", { name: `Change to \`${asked}\`?`, exact: true });

/** A finger on the button `name` of the panel, once nothing moves on it. */
async function touchButton(page, name) {
  await page.waitForFunction(() =>
    document
      .getAnimations()
      .every((each) => each.playState !== "running" || each.effect?.getComputedTiming().iterations === Infinity),
  );
  const { x, y } = await centerOf(page, name);
  await touch(x, y, 60);
}

/** What the tray's menu has checked, and what it lets pick. */
const checkedInTray = async (plinth) =>
  (await plinth.trayTemplates()).filter(({ checked }) => checked).map(({ name }) => name);
const enabledInTray = async (plinth) => [...new Set((await plinth.trayTemplates()).map(({ enabled }) => enabled))];

/** Until the tray's menu has `name` checked and nothing else. */
const expectChecked = (plinth, name) => expect.poll(() => checkedInTray(plinth), CHANGED).toEqual([name]);

/** The line under the picker of the settings, and the picker. */
const settingsLine = (settings) => settings.locator(".settings-window__waiting");
const picker = (settings) => settings.getByRole("combobox", { name: "Template", exact: true });
const shownInSettings = (settings) => picker(settings).evaluate((select) => select.selectedOptions[0]?.text);

const prefsOf = ({ dir }) => readFileSync(join(dir, "prefs.json"), "utf8");
const chosen = (plinth) => JSON.parse(prefsOf(plinth)).last_template;

test("an application brings its template, leaving it brings back the chosen one, and a glance changes nothing", async ({
  desk,
}) => {
  const { front } = desk;
  const plinth = await desk.plinth({ "notepad.exe": "notes/" });
  await expectShown(plinth, "mine");
  const saved = prefsOf(plinth);
  const from = Date.now();

  const notepad = await desk.notepad();
  await expectShown(plinth, "notes");
  await expectInFront(front, notepad.hwnd);
  await shot(plinth.page, "applications-notepad");

  // Another one without a template of its own is leaving.
  const charmap = await desk.charmap();
  await expectShown(plinth, "mine");
  await expectInFront(front, charmap.hwnd);

  await toFront(notepad.hwnd);
  await expectShown(plinth, "notes");
  await expectInFront(front, notepad.hwnd);

  await test.step("in front for less than half a second, it does not count", async () => {
    const start = Date.now();
    await glance(charmap.hwnd, notepad.hwnd, 250);
    await expectStill(plinth, "notes", start);
    const windows = front.seen(start);
    const glanced = windows.findIndex(({ hwnd }) => hwnd === charmap.hwnd);
    expect(glanced, "the other one was in front").toBeGreaterThan(-1);
    const back = windows.findIndex(({ hwnd }, i) => i > glanced && hwnd === notepad.hwnd);
    expect(back, "and then this one again").toBeGreaterThan(glanced);
    expect(windows[back].at - windows[glanced].at, "for how long").toBeLessThan(STEADY_MS);
  });

  await test.step("closing a program is leaving it too", async () => {
    await toFront(charmap.hwnd);
    await expectShown(plinth, "mine");
    // Windows brings the one behind by itself.
    await charmap.close();
    await expectInFront(front, notepad.hwnd);
    await expectShown(plinth, "notes");
    await notepad.close();
    await expectShown(plinth, "mine");
  });

  expect(prefsOf(plinth), "what is saved").toBe(saved);
  expectPlinthNeverInFront(front, from);
});

test("the taskbar, the Start menu, Alt+Tab and Plinth's own windows change nothing", async ({ desk }) => {
  const { front } = desk;
  const plinth = await desk.plinth({ "notepad.exe": "notes/" }, { settings: true });
  const { panel } = plinth;
  const notepad = await desk.notepad();
  await expectShown(plinth, "notes");
  const from = Date.now();

  await test.step("the taskbar", async () => {
    await clickTaskbar();
    await expect.poll(() => front.now().kind).toBe("Shell_TrayWnd");
    await expectStill(plinth, "notes", from);
  });

  await test.step("the Start menu", async () => {
    await openStart();
    await expect.poll(() => front.now().kind).toBe("Windows.UI.Core.CoreWindow");
    await expectStill(plinth, "notes", from);
    await closeStart();
  });

  await test.step("the settings of Plinth", async () => {
    const settings = await settingsWindow(plinth.child.pid);
    await toFront(settings);
    await expectInFront(front, settings);
    await expectStill(plinth, "notes", from);
  });

  await test.step("Alt+Tab, held", async () => {
    await toFront(notepad.hwnd);
    await expectInFront(front, notepad.hwnd);
    const held = await altTab({ holdMs: 2_000 });
    // Once it is up Windows brings another window, which may well count: only what came before is looked at.
    expect(panel.seen(from, held.to).map(({ template }) => template)).toEqual(["notes"]);
    // The list of windows was there for long enough to have counted.
    const list = front.seen(held.from, held.to).find(({ hwnd }) => hwnd !== notepad.hwnd);
    expect(list?.program, "what is in front meanwhile").toBe("explorer.exe");
    expect(held.to - list.at).toBeGreaterThan(2 * STEADY_MS);
  });
});

test("a folder and the desktop do count as leaving", async ({ desk }) => {
  const { front } = desk;
  const plinth = await desk.plinth({ "notepad.exe": "notes/" });
  const notepad = await desk.notepad();
  await expectShown(plinth, "notes");
  const from = Date.now();

  const opened = await desk.folder();
  await expectInFront(front, opened.hwnd);
  await expectShown(plinth, "mine");
  await opened.close();
  await toFront(notepad.hwnd);
  await expectShown(plinth, "notes");

  await showDesktop();
  await expect.poll(() => front.now().kind).toMatch(/^(Progman|WorkerW)$/);
  await expectShown(plinth, "mine");

  await toFront(notepad.hwnd);
  await expectShown(plinth, "notes");
  expectPlinthNeverInFront(front, from);
});

test("closed behind the taskbar it stops counting, and Plinth starts with what is in front", async ({ desk }) => {
  const { front } = desk;
  const first = await desk.plinth({ "notepad.exe": "notes/" });
  const notepad = await desk.notepad();
  await expectShown(first, "notes");

  const withIt = await first.restart();
  await expectShown(withIt, "notes");
  await expectInFront(front, notepad.hwnd);
  expect(chosen(withIt)).toBe("mine/");

  const from = Date.now();
  await clickTaskbar();
  await expectStill(withIt, "notes", from);
  await notepad.close();
  await expectShown(withIt, "mine");
  // Nothing else came to the front to say so.
  expect(front.now().kind).toBe("Shell_TrayWnd");

  // Closed while it shows the one of the application, and opened without it.
  const again = await desk.notepad();
  await expectShown(withIt, "notes");
  const start = Date.now();
  const without = await withIt.restart(again.close);
  await expectStill(without, "mine", start);
  expect(chosen(without)).toBe("mine/");
});

test("leaving lets go of what is held and stops the loop, and coming back does not start them again", async ({
  desk,
}) => {
  const plinth = await desk.plinth({ "notepad.exe": "notes/" });
  const { page } = plinth;
  const charmap = await desk.charmap();
  const notepad = await desk.notepad();
  const text = () => notepadText(notepad.hwnd);
  await expectShown(plinth, "notes");

  await press(page, "Hold");
  await press(page, "Loop");
  await expect.poll(text, TYPED).toMatch(/^wff+$/);
  expect((await active(page)).sort()).toEqual(["Hold", "Loop"]);
  expect(await isKeyDown(W)).toBe(true);

  await toFront(charmap.hwnd);
  await expectShown(plinth, "mine");
  await expect.poll(() => isKeyDown(W), { ...TYPED, message: "the key held is down" }).toBe(false);
  const typed = await text();

  // A loop that went on would write here from the moment it is back.
  await toFront(notepad.hwnd);
  await expectShown(plinth, "notes");
  await expectStill(plinth, "notes", Date.now());
  expect(await text(), "nothing more is written").toBe(typed);
  expect(await active(page)).toEqual([]);
  expect(await isKeyDown(W)).toBe(false);

  // The same loop does write when it is the user who starts it, so its silence meant something.
  await press(page, "Loop");
  await expect.poll(async () => (await text()).length, TYPED).toBeGreaterThan(typed.length + 1);
  await press(page, "Loop");
  await expect.poll(() => active(page)).toEqual([]);
});

test("a template comes back on the page it was left on", async ({ desk }) => {
  const { front } = desk;
  const plinth = await desk.plinth({ "notepad.exe": "notes/" });
  const { page } = plinth;
  const charmap = await desk.charmap();
  const notepad = await desk.notepad();
  await expectShown(plinth, "notes");
  const settledOn = async (where) => {
    await expect(page.getByRole("img", { name: where, exact: true })).toBeVisible();
    await expect(page.locator(".page-slide")).toHaveCount(1);
  };
  await settledOn("Page 1 of 2");
  const right = await centerOf(page, "Loop");
  const left = await centerOf(page, "Notes");
  await swipe(right.x, right.y, left.x, 250);
  await settledOn("Page 2 of 2");

  await toFront(charmap.hwnd);
  await expectShown(plinth, "mine");
  await toFront(notepad.hwnd);
  await expectShown(plinth, "notes");
  await expectInFront(front, notepad.hwnd);

  await settledOn("Page 2 of 2");
  await expect(button(page, "Loop")).toHaveCount(0);
  await shot(page, "applications-same-page");

  // Its buttons are the ones that work there, from the first press.
  await press(page, "Notes");
  await expect.poll(() => notepadText(notepad.hwnd), TYPED).toBe("o");
});

test("between two applications with the same template nothing stops", async ({ desk }) => {
  const plinth = await desk.plinth({ "notepad.exe": "notes/", "charmap.exe": "notes/" });
  const { page } = plinth;
  const charmap = await desk.charmap();
  const notepad = await desk.notepad();
  const text = () => notepadText(notepad.hwnd);
  await expectShown(plinth, "notes");
  await press(page, "Loop");
  await expect.poll(text, TYPED).toMatch(/^ff+$/);

  const from = Date.now();
  await toFront(charmap.hwnd);
  await expectStill(plinth, "notes", from);
  expect(await active(page)).toEqual(["Loop"]);
  const typed = await text();
  await toFront(notepad.hwnd);
  await expect.poll(async () => (await text()).length, TYPED).toBeGreaterThan(typed.length + 1);

  await press(page, "Loop");
  await expect.poll(() => active(page)).toEqual([]);
});

test("a locked panel keeps its template and its loop, and unlocking it catches up", async ({ desk }) => {
  const plinth = await desk.plinth({ "notepad.exe": "notes/" });
  const { page } = plinth;
  const charmap = await desk.charmap();
  const notepad = await desk.notepad();
  const text = () => notepadText(notepad.hwnd);
  await expectShown(plinth, "notes");

  // The lock comes first: turning it on stops a loop.
  await press(page, "Lock");
  await expect(button(page, "Lock")).toHaveAttribute("aria-pressed", "true");
  await press(page, "Loop");
  await expect.poll(text, TYPED).toMatch(/^ff+$/);

  const from = Date.now();
  await toFront(charmap.hwnd);
  await expectStill(plinth, "notes", from);
  expect(await active(page)).toEqual(["Loop"]);
  const typed = await text();
  await toFront(notepad.hwnd);
  await expect.poll(async () => (await text()).length, TYPED).toBeGreaterThan(typed.length + 1);
  await toFront(charmap.hwnd);
  await expectStill(plinth, "notes", from);
  await shot(page, "applications-locked");

  await press(page, "Lock");
  await expectShown(plinth, "mine");
  await expect(button(page, "Lock")).toHaveAttribute("aria-pressed", "false");
  expect(await active(page)).toEqual([]);

  // Unlocked, it follows the applications again.
  await toFront(notepad.hwnd);
  await expectShown(plinth, "notes");
});

test("an application whose template does not load leaves the chosen one, until it is mended", async ({ desk }) => {
  const plinth = await desk.plinth(
    { "notepad.exe": "broken.yaml", "charmap.exe": "notes/" },
    { files: { "templates/broken.yaml": "pages: [" } },
  );
  await desk.charmap();
  await expectShown(plinth, "notes");

  // From the one of another application, so it is seen to go back to the chosen one.
  const notepad = await desk.notepad();
  await expectShown(plinth, "mine");
  await expectStill(plinth, "mine", Date.now());
  expect(chosen(plinth)).toBe("mine/");

  writeFileSync(join(plinth.dir, "templates", "broken.yaml"), readFileSync(join(GLYPHS, "template.yaml")));
  plinth.pickInTray("reload-templates");
  await expectShown(plinth, "glyphs");
  await expectInFront(desk.front, notepad.hwnd);
});

test("the largest template is on the panel in time", async ({ desk }) => {
  const { front } = desk;
  const plinth = await desk.plinth(
    { "notepad.exe": "niebla/", "charmap.exe": "glyphs/" },
    { templates: [NIEBLA, GLYPHS] },
  );
  const { page, panel } = plinth;
  const notepad = await desk.notepad();
  await expectShown(plinth, "niebla");
  const charmap = await desk.charmap();
  await expectShown(plinth, "glyphs");
  const from = Date.now();

  /** How long `template` takes to be there, and with every picture of it loaded, once `hwnd` is in front. */
  const change = async (hwnd, template) => {
    const start = Date.now();
    const loaded = page.waitForFunction(
      (mark) =>
        [...document.querySelectorAll(".panel button")].some((each) => each.textContent.trim() === mark) &&
        [...document.images].every((image) => image.complete) &&
        Date.now(),
      MARKS[template],
      { timeout: 15_000 },
    );
    const [handle] = await Promise.all([loaded, toFront(hwnd)]);
    await expectShown(plinth, template);
    const { at } = front.seen(start).find((one) => one.hwnd === hwnd);
    return { there: panel.seen(start).at(-1).at - at, loaded: (await handle.jsonValue()) - at };
  };

  const times = {
    niebla: await change(notepad.hwnd, "niebla"),
    glyphs: await change(charmap.hwnd, "glyphs"),
    "niebla again": await change(notepad.hwnd, "niebla"),
  };
  console.log(`From the window in front to the panel, in ms: ${JSON.stringify(times)}`);
  await shot(page, "applications-niebla");

  for (const [name, { there, loaded }] of Object.entries(times)) {
    expect(Math.max(there, loaded), name).toBeLessThan(CHANGE_MS);
    expect(there, `${name}, before the application counts`).toBeGreaterThanOrEqual(STEADY_MS - 100);
  }
  // From one application to another that has its own, the chosen one is not seen in between.
  expect(panel.seen(from).map(({ template }) => template)).toEqual(["glyphs", "niebla", "glyphs", "niebla"]);
  expectPlinthNeverInFront(front, from);
});

test("Contraband for developers is there with its application, and the chosen one is back with any other", async ({ desk }) => {
  const { front } = desk;
  // The Notepad is in the place of herdr-app, which this computer does not have.
  const plinth = await desk.plinth({ "notepad.exe": "contraband-dev/" }, { templates: [CONTRABAND_DEV] });
  await expectShown(plinth, "mine");
  const saved = prefsOf(plinth);
  const from = Date.now();

  const notepad = await desk.notepad();
  await expectShown(plinth, "dev");
  await expectInFront(front, notepad.hwnd);
  await shot(plinth.page, "applications-contraband-dev");

  const charmap = await desk.charmap();
  await expectShown(plinth, "mine");
  await expectInFront(front, charmap.hwnd);

  await toFront(notepad.hwnd);
  await expectShown(plinth, "dev");
  await expectInFront(front, notepad.hwnd);

  expect(plinth.panel.seen(from).map(({ template }) => template)).toEqual(["mine", "dev", "mine", "dev"]);
  expect(chosen(plinth)).toBe("mine/");
  expect(prefsOf(plinth), "what is saved").toBe(saved);
  expectPlinthNeverInFront(front, from);
});

test("an application added in the settings brings its template, and removed it does not", async ({ desk }) => {
  const { front } = desk;
  const plinth = await desk.plinth({}, { settings: true });
  const { settingsPage: settings, dir } = plinth;
  const charmap = await desk.charmap();
  // In front of it, one with no template: what is added is not in use yet.
  const notepad = await desk.notepad();
  await expectInFront(front, notepad.hwnd);
  await expectShown(plinth, "mine");
  const prefs = prefsOf(plinth);
  const saved = () => JSON.parse(readFileSync(join(dir, "applications.json"), "utf8")).applications;

  await settings
    .getByRole("navigation", { name: "Sections", exact: true })
    .getByRole("button", { name: "Applications", exact: true })
    .click();
  const view = settings.getByRole("region", { name: "Applications", exact: true });
  const rows = view.getByRole("list", { name: "Applications with a template", exact: true }).getByRole("listitem");
  const add = view.getByRole("button", { name: "Add application…", exact: true });
  await expect(rows).toHaveCount(0);
  const from = Date.now();

  await test.step("the programs that are open are offered, and not Windows' own nor Plinth", async () => {
    await add.click();
    const open = view.getByRole("group", { name: "Add an application", exact: true }).getByRole("button");
    await expect(open.filter({ hasText: "charmap.exe" })).toHaveCount(1, CHANGED);
    await expect(open.filter({ hasText: "notepad.exe" })).toHaveCount(1);
    await expect(open.filter({ hasText: "explorer.exe" })).toHaveCount(0);
    await expect(open.filter({ hasText: basename(EXE).toLowerCase() })).toHaveCount(0);
    await shot(settings, "applications-adding");
    await open.filter({ hasText: "charmap.exe" }).click();
  });

  await test.step("with its template it is saved, and the panel waits for it to be in use", async () => {
    await expect(rows).toHaveCount(1);
    await expect(rows.getByText("charmap.exe", { exact: true })).toBeVisible();
    expect(saved(), "saved before it has a template").toEqual([]);
    await rows.getByRole("combobox").selectOption({ label: "notes/" });
    await expect.poll(saved, CHANGED).toEqual([
      { program: "charmap.exe", name: expect.stringMatching(/./), template: "notes/" },
    ]);
    await expect(settings.getByRole("alert")).toHaveCount(0);
    await shot(settings, "applications-added");
    await expectStill(plinth, "mine", from);
  });

  await toFront(charmap.hwnd);
  await expectShown(plinth, "notes");
  await expectInFront(front, charmap.hwnd);
  await expect(rows.getByRole("combobox")).toHaveAccessibleDescription("");

  // It is the one in use: without it the user's own is back at once.
  await rows.getByRole("button", { name: /^Remove ./ }).click();
  await expectShown(plinth, "mine");
  await expect(rows).toHaveCount(0);
  await expect(add).toBeVisible();
  expect(saved()).toEqual([]);

  // And coming back to it changes nothing.
  await toFront(notepad.hwnd);
  const removed = Date.now();
  await toFront(charmap.hwnd);
  await expectStill(plinth, "mine", removed);
  expect(prefsOf(plinth), "what the user chose").toBe(prefs);
});

test("the file of a program is chosen in a dialog over the settings, and its application waits for a template", async ({
  desk,
}) => {
  const { front } = desk;
  const plinth = await desk.plinth({}, { settings: true });
  const { settingsPage: settings, child, dir } = plinth;
  const saved = () => JSON.parse(readFileSync(join(dir, "applications.json"), "utf8")).applications;
  const window = await settingsWindow(child.pid);
  await settings
    .getByRole("navigation", { name: "Sections", exact: true })
    .getByRole("button", { name: "Applications", exact: true })
    .click();
  const view = settings.getByRole("region", { name: "Applications", exact: true });
  const rows = view.getByRole("list", { name: "Applications with a template", exact: true }).getByRole("listitem");
  const adding = view.getByRole("group", { name: "Add an application", exact: true });
  const chooseFile = adding.getByRole("button", { name: "Choose a file…", exact: true });
  await view.getByRole("button", { name: "Add application…", exact: true }).click();
  await expect(chooseFile).toBeVisible(CHANGED);

  /** Asks for the dialog with the settings in front, as whoever presses the button has them. */
  const openDialog = async () => {
    await toFront(window);
    await expectInFront(front, window);
    const dialog = await desk.fileDialog(plinth, () => chooseFile.click());
    await expectInFront(front, dialog.hwnd);
    return dialog;
  };

  await test.step("it is Plinth's, in front of its settings", async () => {
    const dialog = await openDialog();
    expect(front.now()).toMatchObject({ pid: child.pid, kind: "#32770" });
    expect(dialog.owner, "the window it belongs to").toBe(window);
    // The settings are always on top: under them nobody would see it.
    expect(await isAbove(dialog.hwnd, window), "it is over the settings").toBe(true);
    await closeWindow(dialog.hwnd);
  });

  await test.step("closed without a file, the list is still there", async () => {
    await pause(STILL_MS);
    await expect(chooseFile).toBeVisible();
    await expect(rows).toHaveCount(0);
    await expect(settings.getByRole("alert")).toHaveCount(0);
  });

  await test.step("with a file, its application is there without a template", async () => {
    const dialog = await openDialog();
    await pickFile(dialog.hwnd, join(process.env.SystemRoot ?? "C:\\Windows", "System32", "charmap.exe"));
    await expect(rows).toHaveCount(1, CHANGED);
    await expect(rows.getByText("charmap.exe", { exact: true })).toBeVisible();
    await expect(rows.getByRole("combobox")).toHaveValue("");
    await expect(rows.getByRole("button")).toHaveText(["Back"]);
    await expect(adding).toHaveCount(0);
    await expect(settings.getByRole("alert")).toHaveCount(0);
    expect(saved(), "saved before it has a template").toEqual([]);
    await shot(settings, "applications-file");
  });

  await rows.getByRole("combobox").selectOption({ label: "notes/" });
  await expect.poll(saved, CHANGED).toEqual([
    { program: "charmap.exe", name: expect.stringMatching(/./), template: "notes/" },
  ]);
});

/** How a key of the record reads, by its scan code: `f`, what `Loop` sends, and `w`, what `Hold` holds. */
const [LOOP_DOWN, LOOP_UP, HOLD_DOWN, HOLD_UP] = ["key 33 down", "key 33 up", "key 17 down", "key 17 up"];

test("a template picked with an application in use is asked on the panel, and stays until it closes", async ({ desk }) => {
  const { front } = desk;
  // Written down: the keys are counted whatever is in front.
  const plinth = await desk.plinth({ "notepad.exe": "notes/" }, { record: true });
  const { page, panel, dir } = plinth;
  const times = (line) => plinth.recorded().split("\n").filter((one) => one === line).length;
  const associations = () => readFileSync(join(dir, "applications.json"), "utf8");
  const [prefs, saved] = [prefsOf(plinth), associations()];
  const notepad = await desk.notepad();
  await expectShown(plinth, "notes");
  await expectChecked(plinth, "notes/");
  const from = Date.now();

  /** The loop starts `more` rounds from now on. */
  const expectLoopGoesOn = async (more = 3) => {
    const before = times(LOOP_DOWN);
    await expect.poll(() => times(LOOP_DOWN), TYPED).toBeGreaterThanOrEqual(before + more);
  };
  await press(page, "Hold");
  await press(page, "Loop");
  await expectLoopGoesOn();

  await test.step("it asks, and nothing changes meanwhile", async () => {
    plinth.pickInTray("template:glyphs/");
    await expect(question(page, "glyphs/")).toBeVisible(CHANGED);
    await expect(question(page, "glyphs/")).toHaveAccessibleDescription("notepad.exe uses `notes/`.");
    await expectLoopGoesOn();
    await pause(STILL_MS);
    expect(panel.seen(from).map(({ template }) => template)).toEqual(["notes"]);
    expect((await active(page)).sort()).toEqual(["Hold", "Loop"]);
    expect([times(HOLD_DOWN), times(HOLD_UP)], "the key held, down and up").toEqual([1, 0]);
    await expect(question(page, "glyphs/")).toBeVisible();
    expect(await checkedInTray(plinth)).toEqual(["notes/"]);
    await shot(page, "applications-question");
  });

  await test.step("Keep, with a finger, leaves everything as it was", async () => {
    await touchButton(page, "Keep `notes/`");
    await expect(question(page, "glyphs/")).toHaveCount(0);
    await expectLoopGoesOn();
    await expectStill(plinth, "notes", from);
    expect((await active(page)).sort()).toEqual(["Hold", "Loop"]);
    expect([times(HOLD_DOWN), times(HOLD_UP)], "the key held, down and up").toEqual([1, 0]);
    expect(await checkedInTray(plinth)).toEqual(["notes/"]);
    console.log(`In front after Keep: ${JSON.stringify(front.now())}`);
  });

  await test.step("Change, with a finger, brings the one picked and lets go of everything", async () => {
    plinth.pickInTray("template:glyphs/");
    await expect(question(page, "glyphs/")).toBeVisible(CHANGED);
    await touchButton(page, "Change");
    await expectShown(plinth, "glyphs");
    await expect(question(page, "glyphs/")).toHaveCount(0);
    await expectChecked(plinth, "glyphs/");
    expect(await active(page)).toEqual([]);
    await expect.poll(() => times(HOLD_UP), TYPED).toBe(1);
    const [rounds, ups] = [times(LOOP_DOWN), times(LOOP_UP)];
    expect(ups, "every key of the loop is up").toBe(rounds);
    await expectStill(plinth, "glyphs", Date.now());
    expect(times(LOOP_DOWN), "the loop has stopped").toBe(rounds);
    console.log(`In front after Change: ${JSON.stringify(front.now())}`);
  });
  // The dialog takes the focus from nobody.
  await expectInFront(front, notepad.hwnd);

  const charmap = await desk.charmap();
  await expectShown(plinth, "mine");
  await expectChecked(plinth, "mine/");
  await toFront(notepad.hwnd);
  await expectShown(plinth, "glyphs");
  await expectChecked(plinth, "glyphs/");
  // Neither the user's own nor the application's has changed.
  expect(prefsOf(plinth), "what the user chose").toBe(prefs);
  expect(associations(), "the template of each application").toBe(saved);

  await toFront(charmap.hwnd);
  await expectShown(plinth, "mine");
  await notepad.close();
  const again = await desk.notepad();
  await expectInFront(front, again.hwnd);
  await expectShown(plinth, "notes");
  await expectStill(plinth, "notes", Date.now());
  expectPlinthNeverInFront(front, from);
});

test("the last template picked is the one asked about, and leaving the application takes the question away", async ({
  desk,
}) => {
  const plinth = await desk.plinth(
    { "notepad.exe": "notes/" },
    { settings: true, files: { "templates/broken.yaml": "pages: [" } },
  );
  const { page, panel, settingsPage: settings } = plinth;
  const charmap = await desk.charmap();
  const notepad = await desk.notepad();
  await expectShown(plinth, "notes");
  await expect(settingsLine(settings)).toHaveText("notepad.exe is in use. mine/ comes back when you leave it.", CHANGED);
  const from = Date.now();

  plinth.pickInTray("template:glyphs/");
  await expect(question(page, "glyphs/")).toBeVisible(CHANGED);
  await expect(settingsLine(settings)).toHaveText("Answer on the panel: change to glyphs/?", CHANGED);
  // Chosen in the settings, without coming to the front.
  await picker(settings).selectOption({ label: "mine/" });
  await expect(question(page, "mine/")).toBeVisible(CHANGED);
  await expect(page.getByRole("alertdialog")).toHaveCount(1);
  await expect(settingsLine(settings)).toHaveText("Answer on the panel: change to mine/?", CHANGED);
  await expect.poll(() => shownInSettings(settings), CHANGED).toBe("notes/");
  await shot(settings, "applications-question-settings");

  // The one there is, picked again, is as Keep.
  plinth.pickInTray("template:notes/");
  await expect(page.getByRole("alertdialog")).toHaveCount(0, CHANGED);
  await expect(settingsLine(settings)).toHaveText("notepad.exe is in use. mine/ comes back when you leave it.", CHANGED);

  // One that does not load is refused, not asked about.
  await picker(settings).selectOption({ label: "broken (invalid)" });
  await expect(settings.getByRole("alert")).toHaveText(/^broken did not load: ./, CHANGED);
  await expectStill(plinth, "notes", from);

  plinth.pickInTray("template:glyphs/");
  await expect(question(page, "glyphs/")).toBeVisible(CHANGED);
  await toFront(charmap.hwnd);
  await expectShown(plinth, "mine");
  await expect(page.getByRole("alertdialog")).toHaveCount(0);
  await expect(settingsLine(settings)).toHaveCount(0, CHANGED);

  // Back to it, the question does not come back, and nothing was changed to.
  await toFront(notepad.hwnd);
  await expectShown(plinth, "notes");
  await expectStill(plinth, "notes", Date.now());
  expect(panel.seen(from).map(({ template }) => template)).toEqual(["notes", "mine", "notes"]);
  expect(chosen(plinth)).toBe("mine/");
});

test("a_new_title_is_told_to_the_panel_the_tray_and_the_list", async ({ desk }) => {
  const plinth = await desk.plinth({ "notepad.exe": "notes/" }, { settings: true });
  const { page, settingsPage: settings } = plinth;
  const file = join(plinth.dir, "templates", "mine", "template.yaml");
  const before = readFileSync(file, "utf8");
  await desk.notepad();
  await expectShown(plinth, "notes");
  // The panel says what a template is called when it asks about it.
  plinth.pickInTray("template:mine/");
  await expect(question(page, "mine/")).toBeVisible(CHANGED);

  await settings
    .getByRole("navigation", { name: "Sections", exact: true })
    .getByRole("button", { name: "Templates", exact: true })
    .click();
  const library = settings.getByRole("region", { name: "Templates", exact: true });
  const mine = library.getByRole("list", { name: "My templates", exact: true }).getByRole("listitem");
  await library.getByRole("button", { name: "Rename mine/", exact: true }).click();
  await library.getByRole("textbox", { name: "Title", exact: true }).fill("Mist 霧");
  await library.getByRole("button", { name: "Done", exact: true }).click();

  await expect(mine.filter({ hasText: "Mist 霧" })).toHaveCount(1, CHANGED);
  await expect(mine.filter({ hasText: "mine/" })).toHaveCount(0);
  await expect(settings.getByRole("alert")).toHaveCount(0);
  await expect(question(page, "Mist 霧")).toBeVisible(CHANGED);
  const inTray = async () => (await plinth.trayTemplates()).map(({ name }) => name);
  await expect.poll(inTray, CHANGED).toContain("Mist 霧");
  expect(await inTray()).not.toContain("mine/");
  await shot(settings, "applications-new-title");

  // The same template, in the same folder, and nothing else of its file.
  expect(chosen(plinth)).toBe("mine/");
  expect(readFileSync(file, "utf8")).toBe(before.replace('author: "plinth" }', 'author: "plinth", name: "Mist 霧" }'));
});

test("another display chosen while the panel asks takes the question away with the template that does not fit there", async ({
  desk,
}) => {
  // Eight rows fit the whole display, and not the window of the panel.
  const tall = readFileSync(join(NOTES, "template.yaml"), "utf8").replace("rows: 2", "rows: 8");
  const plinth = await desk.plinth(
    { "notepad.exe": "tall.yaml" },
    { settings: true, files: { "templates/tall.yaml": tall } },
  );
  const { page, settingsPage: settings } = plinth;
  const notepad = await desk.notepad();
  await expectInFront(desk.front, notepad.hwnd);
  await expectStill(plinth, "mine", Date.now());
  // Without coming to the front, so Notepad is still the one in use.
  const place = (name) => settings.getByRole("radio", { name, exact: true }).evaluate((radio) => radio.click());
  await place("Full screen");
  await expectShown(plinth, "notes");

  plinth.pickInTray("template:glyphs/");
  await expect(question(page, "glyphs/")).toBeVisible(CHANGED);
  await place("Window");
  await expectShown(plinth, "mine");
  await expect(page.getByRole("alertdialog")).toHaveCount(0, CHANGED);
  await expect(settingsLine(settings)).toHaveCount(0, CHANGED);

  // There again, it is the one of the application, and nothing is asked.
  await place("Full screen");
  await expectShown(plinth, "notes");
  await expectStill(plinth, "notes", Date.now());
  expect(chosen(plinth)).toBe("mine/");
});

test("with an application that has no template, or one that does not load, a pick is the user's own", async ({ desk }) => {
  const plinth = await desk.plinth({ "notepad.exe": "broken.yaml" }, { files: { "templates/broken.yaml": "pages: [" } });
  await desk.charmap();
  await expectShown(plinth, "mine");

  for (const [name, open] of [
    ["glyphs", undefined],
    ["notes", desk.notepad],
  ]) {
    if (open) {
      await open();
      // Long enough in front to count.
      await expectStill(plinth, "glyphs", Date.now());
    }
    plinth.pickInTray(`template:${name}/`);
    await expectShown(plinth, name);
    await expect.poll(() => chosen(plinth), CHANGED).toBe(`${name}/`);
    await expectChecked(plinth, `${name}/`);
    await expectStill(plinth, name, Date.now());
  }
});

test("a locked panel greys its templates in the tray and in the settings, and no pick changes it", async ({ desk }) => {
  const plinth = await desk.plinth({ "notepad.exe": "notes/" }, { settings: true });
  const { page, settingsPage: settings, dir } = plinth;
  const LOCKED = "Panel locked: unlock it to change template";
  const charmap = await desk.charmap();
  const notepad = await desk.notepad();
  await expectShown(plinth, "notes");
  await expectChecked(plinth, "notes/");
  const names = (await plinth.trayTemplates()).map(({ name }) => name);
  expect(names).toEqual(expect.arrayContaining(["glyphs/", "mine/", "notes/"]));
  expect(await enabledInTray(plinth)).toEqual([true]);
  await expect(picker(settings)).toBeEnabled();
  const prefs = prefsOf(plinth);
  // The settings are always on top, and on a small display they cover the whole panel: the mouse of
  // Windows would press them instead.
  const pressCovered = async (name) => {
    await expect(page.locator(".page-slide")).toHaveCount(1);
    await button(page, name).click();
  };

  /** Locked, `template` stays whatever is picked, and nothing is said on the panel. */
  const expectLocked = async (template) => {
    await expect.poll(() => enabledInTray(plinth), CHANGED).toEqual([false]);
    expect(await checkedInTray(plinth), "the mark stays where it was").toEqual([`${template}/`]);
    expect((await plinth.trayTemplates()).map(({ name }) => name)).toEqual(names);
    await expect(picker(settings)).toBeDisabled(CHANGED);
    await expect(settingsLine(settings)).toHaveText(LOCKED, CHANGED);
    expect(await shownInSettings(settings)).toBe(`${template}/`);
    const from = Date.now();
    plinth.pickInTray("template:glyphs/");
    await expectStill(plinth, template, from);
    expect(await checkedInTray(plinth)).toEqual([`${template}/`]);
    await expect(settings.getByRole("alert")).toHaveCount(0);
    await expect(button(page, "Lock")).toHaveAttribute("aria-pressed", "true");
  };
  const expectUnlocked = async (template) => {
    await expectShown(plinth, template);
    await expect.poll(() => enabledInTray(plinth), CHANGED).toEqual([true]);
    await expectChecked(plinth, `${template}/`);
    await expect(picker(settings)).toBeEnabled(CHANGED);
  };

  await test.step("with an application in use", async () => {
    await pressCovered("Lock");
    await expectLocked("notes");
    await shot(settings, "applications-locked-settings");
  });

  await test.step("its template can be changed, and it comes when the panel is unlocked", async () => {
    await settings
      .getByRole("navigation", { name: "Sections", exact: true })
      .getByRole("button", { name: "Applications", exact: true })
      .click();
    const from = Date.now();
    await settings.getByRole("combobox", { name: "Template for notepad.exe", exact: true }).selectOption({ label: "glyphs/" });
    await expect
      .poll(() => JSON.parse(readFileSync(join(dir, "applications.json"), "utf8")).applications, CHANGED)
      .toEqual([{ program: "notepad.exe", name: "notepad.exe", template: "glyphs/" }]);
    await expectStill(plinth, "notes", from);
    await pressCovered("Lock");
    await expectUnlocked("glyphs");
  });

  await test.step("without one too", async () => {
    await toFront(charmap.hwnd);
    await expectShown(plinth, "mine");
    await pressCovered("Lock");
    await expectLocked("mine");
    // The one there was comes to the front, and waits for the lock.
    const from = Date.now();
    await toFront(notepad.hwnd);
    await expectStill(plinth, "mine", from);
    await pressCovered("Lock");
    await expectUnlocked("glyphs");
  });
  expect(prefsOf(plinth), "what the user chose").toBe(prefs);
});
