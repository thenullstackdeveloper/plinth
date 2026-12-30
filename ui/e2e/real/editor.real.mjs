import { readdirSync, readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

import { expect, test as base } from "@playwright/test";

import { centerOf, EXE, shot, startPlinth } from "./plinth.mjs";
import {
  altTab,
  chord,
  click,
  closeStart,
  closeWindow,
  isMinimized,
  kill,
  minimize,
  notepadText,
  openCharmap,
  openNotepad,
  openStart,
  resolution,
  setResolution,
  settingsWindow,
  spanishKeyboard,
  toFront,
} from "./windows.mjs";

const TEMPLATE = fileURLToPath(new URL("./panel", import.meta.url));
const NIEBLA = fileURLToPath(new URL("../../../crates/plinth-tauri/tests/reference/niebla", import.meta.url));

/** Scan codes, as a keyboard sends them. */
const [ESC, TAB, R, CTRL, H, F5, X] = [0x01, 0x0f, 0x13, 0x1d, 0x23, 0x3f, 0x2d];

/** The limit of what Windows and WebView2 do with a key. */
const TAKEN = { timeout: 5_000 };

/** Opens Plinth on `template` with its settings in front, at the buttons. It is closed even if the test fails. */
const test = base.extend({
  // Playwright reads the first parameter: it has to be a pattern.
  editor: async ({}, use) => {
    const open = [];
    try {
      await use(async (template = TEMPLATE) => {
        const plinth = await startPlinth({ template, settings: true });
        open.push(plinth.stop);
        await toFront(await settingsWindow(plinth.child.pid));
        await plinth.settingsPage.getByRole("button", { name: "Buttons", exact: true }).click();
        await plinth.settingsPage.waitForSelector(".editor");
        return plinth;
      });
    } finally {
      for (const stop of open) await stop();
    }
  },
});

test.describe.configure({ timeout: 120_000 });

const list = (settings) => settings.getByRole("list", { name: "Buttons of the page", exact: true });
const save = (settings) => settings.getByRole("button", { name: "Save", exact: true });
const key = (settings) => settings.getByRole("button", { name: /^Press (a new|the) key/ });
const text = ({ dir }) => readFileSync(join(dir, "templates", "panel", "template.yaml"), "utf8");

/** Chooses the button `name` and gives it the keys of `codes`, pressed on the keyboard. */
async function change(settings, name, ...codes) {
  await settings.locator(".editor-panel").getByRole("button", { name, exact: true }).click();
  await key(settings).click();
  await expect(key(settings)).toHaveText("Press the key…");
  await chord(...codes);
}

test("a_key_changed_in_the_editor_is_sent", async ({ editor }) => {
  const plinth = await editor();
  const { page, settingsPage: settings } = plinth;
  const before = text(plinth);
  await change(settings, "Key", H);
  await expect(key(settings)).toHaveText("H", TAKEN);
  expect(text(plinth), "nothing is written before it is saved").toBe(before);
  await shot(settings, "editor-changed");
  await save(settings).click();
  await expect(settings.getByRole("status")).toHaveText("Saved. The panel has it now.");
  // Only the key: the comments and the rest are as they were.
  expect(text(plinth)).toBe(before.replace('keys: "m"', 'keys: "h"'));

  // The settings go over the panel: it could not be pressed.
  await closeWindow(await settingsWindow(plinth.child.pid));
  const notepad = await openNotepad();
  try {
    const { x, y } = await centerOf(page, "Key");
    await click(x, y);
    await expect.poll(() => notepadText(notepad.hwnd), TAKEN).toBe("h");
  } finally {
    await kill(notepad.pid);
  }
});

test("f5_and_ctrl_r_are_captured_and_the_window_stays", async ({ editor }) => {
  const { settingsPage: settings } = await editor();
  await settings.evaluate(() => void (window.isTheSame = true));
  for (const [codes, shown] of [
    [[F5], "F5"],
    [[CTRL, R], "Ctrl + R"],
    [[ESC], "Esc"],
    [[TAB], "Tab"],
  ]) {
    await change(settings, "Key", ...codes);
    await expect(key(settings), shown).toHaveText(shown, TAKEN);
    await expect(key(settings), `${shown} keeps the focus`).toBeFocused();
  }
  // Loaded again, it would have forgotten.
  expect(await settings.evaluate(() => window.isTheSame)).toBe(true);
  await expect(list(settings)).toBeVisible();
});

test("the_page_stays_after_saving", async ({ editor }) => {
  const { page, settingsPage: settings } = await editor();
  // The settings go over the panel, so it is asked as its page does: the second page, and the lock.
  const ask = (cmd, args) => page.evaluate(([cmd, args]) => window.__TAURI_INTERNALS__.invoke(cmd, args), [cmd, args]);
  await ask("navigate", { intent: { kind: "nextPage" } });
  await ask("press", { componentId: "lock", viewKey: "root/second" });
  const before = await ask("render_state");
  expect([before.view.key, before.locked]).toEqual(["root/second", true]);

  await settings.getByRole("tab", { name: "2", exact: true }).click();
  await change(settings, "Other", X);
  await expect(key(settings)).toHaveText("X", TAKEN);
  await save(settings).click();
  await expect(settings.getByRole("status")).toHaveText("Saved. The panel has it now.");
  const after = await ask("render_state");
  expect([after.view.key, after.locked]).toEqual(["root/second", true]);
  expect(after.generation).toBe(before.generation + 1);
  // And it is what is drawn.
  await expect(page.getByRole("button", { name: "Other", exact: true })).toBeVisible();
});

test("a draft of a template with large pictures is checked in time", async ({ editor }) => {
  const { settingsPage: settings } = await editor(NIEBLA);
  const times = await settings.evaluate(async () => {
    const { invoke } = window.__TAURI_INTERNALS__;
    const { key, revision, template } = await invoke("open_editor");
    const all = [];
    for (let turn = 0; turn < 5; turn += 1) {
      const from = performance.now();
      const problem = await invoke("check_edit", { key, revision, draft: template });
      if (problem !== null) throw new Error(problem.message);
      all.push(Math.round(performance.now() - from));
    }
    return all;
  });
  console.log(`check_edit with niebla: ${times.join(", ")} ms`);
  // Over this, the pictures would have to be kept while the template is open.
  expect(Math.min(...times)).toBeLessThan(150);
});

const MINE = fileURLToPath(new URL("./mine", import.meta.url));

test("the_copy_comes_back_with_its_application", async () => {
  // The templates of Plinth, next to the program.
  const bundled = join(dirname(EXE), "templates", "v-rising", "template.yaml");
  const original = readFileSync(bundled, "utf8");
  const applications = (template) => [{ program: "notepad.exe", name: "Notepad", template }];
  const programs = [];
  let plinth;
  try {
    plinth = await startPlinth({
      template: MINE,
      files: { "applications.json": JSON.stringify({ applications: applications("builtin:v-rising/") }) },
      settings: true,
    });
    const { settingsPage: settings, dir } = plinth;
    const button = (name) => plinth.page.getByRole("button", { name, exact: true });
    const press = async (name) => {
      await expect(plinth.page.locator(".page-slide")).toHaveCount(1);
      const { x, y } = await centerOf(plinth.page, name);
      await click(x, y);
    };
    const saved = () => JSON.parse(readFileSync(join(dir, "applications.json"), "utf8")).applications;
    const chosen = () => JSON.parse(readFileSync(join(dir, "prefs.json"), "utf8")).last_template;

    // Only `v-rising` has a Map, and only the user's has a Mine.
    await expect(button("Mine")).toBeVisible();
    const notepad = await openNotepad();
    programs.push(notepad.pid);
    await expect(button("Map")).toBeVisible(TAKEN);

    await test.step("saved, it goes to a copy, and the application has it", async () => {
      // The settings in front leave Notepad as the application in use.
      await toFront(await settingsWindow(plinth.child.pid));
      await settings.getByRole("button", { name: "Buttons", exact: true }).click();
      await settings.waitForSelector(".editor");
      await change(settings, "Map", H);
      await expect(key(settings)).toHaveText("H", TAKEN);
      await expect(settings.locator(".editor").getByRole("status")).toContainText("Saving makes `v-rising");
      await shot(settings, "editor-copy");
      await save(settings).click();
      await expect(settings.locator(".editor").getByRole("status")).toHaveText(
        /^Saved in `v-rising\/?`\. The panel has it now\.$/,
        TAKEN,
      );
      expect(readdirSync(join(dir, "templates")).sort()).toEqual(["mine", "v-rising"]);
      const copy = readFileSync(join(dir, "templates", "v-rising", "template.yaml"), "utf8");
      expect(copy).toBe(original.replace('keys: "m"', 'keys: "h"'));
      expect(readFileSync(bundled, "utf8"), "the one of Plinth").toBe(original);
      expect(saved()).toEqual(applications("v-rising/"));
      expect(chosen(), "what the user chose").toBe("mine/");
      const inTray = async () => (await plinth.trayTemplates()).filter(({ name }) => name === "v-rising/").length;
      await expect.poll(inTray, { ...TAKEN, message: "the tray has the one of Plinth and the copy" }).toBe(2);
      await expect(button("Map")).toBeVisible();
    });

    await test.step("leaving the application and coming back brings the copy", async () => {
      // The settings go over the panel: it could not be pressed.
      await closeWindow(await settingsWindow(plinth.child.pid));
      const charmap = await openCharmap();
      programs.push(charmap.pid);
      await expect(button("Mine")).toBeVisible(TAKEN);
      await toFront(notepad.hwnd);
      await expect(button("Map")).toBeVisible(TAKEN);
      await press("Map");
      await expect.poll(() => notepadText(notepad.hwnd), TAKEN).toBe("h");
    });

    await test.step("and so does opening Plinth again", async () => {
      plinth = await plinth.restart();
      await closeWindow(await settingsWindow(plinth.child.pid));
      await toFront(notepad.hwnd);
      await expect(button("Map")).toBeVisible(TAKEN);
      await press("Map");
      await expect.poll(() => notepadText(notepad.hwnd), TAKEN).toBe("hh");
      expect(saved()).toEqual(applications("v-rising/"));
    });
  } finally {
    await plinth?.stop();
    for (const pid of programs) await kill(pid);
  }
});

const question = (settings, name = "panel") =>
  settings.getByRole("dialog", { name: new RegExp(`^There are unsaved changes in \`${name}/?\`$`) });
const answer = (settings, name) => question(settings).getByRole("button", { name, exact: true });

/** Answers with `name`. The window may be gone before the click is answered: what comes after is what counts. */
const leaveWith = (settings, name) => answer(settings, name).click().catch(() => {});

/** Presses the close button of the window `hwnd`. `closeWindow` fails if it stays, which is for the test to say. */
const pressClose = (hwnd) => closeWindow(hwnd).catch(() => {});

/** The key of `Key`, changed and not saved. */
async function changeKey(settings) {
  await change(settings, "Key", H);
  await expect(key(settings)).toHaveText("H", TAKEN);
  await expect(save(settings)).toBeEnabled();
}

/** Whether Plinth has ended, and with what. */
function endOf({ exited }) {
  let ended = null;
  exited.then((code) => (ended = { code }));
  return () => ended;
}

test("the_close_button_asks_with_changes", async ({ editor }) => {
  const plinth = await editor();
  const { page, child, settingsPage: settings } = plinth;
  const ended = endOf(plinth);
  const before = text(plinth);
  const hwnd = await settingsWindow(child.pid);
  await changeKey(settings);

  await pressClose(hwnd);
  await expect(question(settings)).toBeVisible(TAKEN);
  await shot(settings, "editor-unsaved");
  await answer(settings, "Stay here").click();
  await expect(question(settings)).toHaveCount(0);
  expect(await settingsWindow(child.pid), "the same window is there").toBe(hwnd);
  await expect(key(settings)).toHaveText("H");

  await pressClose(hwnd);
  await expect(question(settings)).toBeVisible(TAKEN);
  await leaveWith(settings, "Discard");
  await expect.poll(() => settings.isClosed(), TAKEN).toBe(true);
  expect(text(plinth), "nothing was saved").toBe(before);
  // Only the window closes.
  await expect(page.getByRole("button", { name: "Key", exact: true })).toBeVisible();
  expect(ended()).toBeNull();
});

test("the close button saves when it is told to", async ({ editor }) => {
  const plinth = await editor();
  const { child, settingsPage: settings } = plinth;
  const before = text(plinth);
  await changeKey(settings);
  await pressClose(await settingsWindow(child.pid));
  await expect(question(settings)).toBeVisible(TAKEN);
  await leaveWith(settings, "Save");
  await expect.poll(() => settings.isClosed(), TAKEN).toBe(true);
  expect(text(plinth)).toBe(before.replace('keys: "m"', 'keys: "h"'));
});

test("the close button asks nothing once the change is undone", async ({ editor }) => {
  const { child, settingsPage: settings } = await editor();
  await changeKey(settings);
  await settings.getByRole("button", { name: "Undo", exact: true }).click();
  await expect(key(settings)).toHaveText("M");
  await expect(save(settings)).toBeDisabled();
  // It fails if the window stays.
  await closeWindow(await settingsWindow(child.pid));
  await expect.poll(() => settings.isClosed(), TAKEN).toBe(true);
});

test("quitting_asks_with_changes", async ({ editor }) => {
  const plinth = await editor();
  const { page, child, settingsPage: settings } = plinth;
  const ended = endOf(plinth);
  const before = text(plinth);
  const hwnd = await settingsWindow(child.pid);
  await changeKey(settings);

  await test.step("in the tray, with the window minimized", async () => {
    await minimize(hwnd);
    plinth.pickInTray("quit");
    await expect.poll(() => isMinimized(hwnd), TAKEN).toBe(false);
    await expect(question(settings)).toBeVisible(TAKEN);
    await answer(settings, "Stay here").click();
    await expect(question(settings)).toHaveCount(0);
    expect(ended()).toBeNull();
  });

  await test.step("on the panel, after its own question", async () => {
    await page.locator(".sidebar").getByRole("button", { name: "Quit", exact: true }).click();
    const asked = page.getByRole("alertdialog", { name: "Quit Plinth?", exact: true });
    await expect(asked).toBeVisible();
    await expect(question(settings), "the panel asks first").toHaveCount(0);
    await asked.getByRole("button", { name: "Quit", exact: true }).click();
    await expect(question(settings)).toBeVisible(TAKEN);
    expect(ended()).toBeNull();
    expect(text(plinth), "nothing is saved before it is asked for").toBe(before);
  });

  await leaveWith(settings, "Save");
  await expect.poll(ended, { timeout: 15_000, message: "Plinth ends by itself" }).toEqual({ code: 0 });
  expect(text(plinth)).toBe(before.replace('keys: "m"', 'keys: "h"'));
});

test("the_tray_asks_with_changes", async ({ editor }) => {
  const plinth = await editor();
  const { page, child, settingsPage: settings } = plinth;
  const before = text(plinth);
  const hwnd = await settingsWindow(child.pid);
  // Only `v-rising` has a Map, and only this one has a Key.
  const onPanel = (name) => page.getByRole("button", { name, exact: true });
  const inEditor = (name) => settings.locator(".editor-panel").getByRole("button", { name, exact: true });
  const checked = async () => (await plinth.trayTemplates()).filter((one) => one.checked).map(({ name }) => name);
  const pick = async () => {
    plinth.pickInTray("template:builtin:v-rising/");
    await expect(question(settings)).toBeVisible(TAKEN);
  };
  await changeKey(settings);

  await test.step("staying, the panel keeps its template", async () => {
    await minimize(hwnd);
    await pick();
    expect(await isMinimized(hwnd)).toBe(false);
    await answer(settings, "Stay here").click();
    await expect(question(settings)).toHaveCount(0);
    await expect(onPanel("Key")).toBeVisible();
    expect(await checked()).toEqual(["panel/"]);
    await expect(key(settings)).toHaveText("H");
  });

  await test.step("discarding, it changes and nothing is saved", async () => {
    await pick();
    await leaveWith(settings, "Discard");
    await expect(onPanel("Map")).toBeVisible(TAKEN);
    await expect.poll(checked, TAKEN).toEqual(["v-rising/"]);
    expect(text(plinth)).toBe(before);
  });
});

test("a template picked in the tray goes on the panel once the changes are saved", async ({ editor }) => {
  const plinth = await editor();
  const { page, settingsPage: settings } = plinth;
  const before = text(plinth);
  await changeKey(settings);
  plinth.pickInTray("template:builtin:v-rising/");
  await expect(question(settings)).toBeVisible(TAKEN);
  await leaveWith(settings, "Save");
  await expect(page.getByRole("button", { name: "Map", exact: true })).toBeVisible(TAKEN);
  expect(text(plinth)).toBe(before.replace('keys: "m"', 'keys: "h"'));
});

test("a draft stays while an application has its own template on the panel", async () => {
  const applications = [{ program: "notepad.exe", name: "Notepad", template: "builtin:v-rising/" }];
  const programs = [];
  let plinth;
  try {
    plinth = await startPlinth({
      template: MINE,
      files: { "applications.json": JSON.stringify({ applications }) },
      settings: true,
    });
    const { page, child, dir, settingsPage: settings } = plinth;
    const onPanel = (name) => page.getByRole("button", { name, exact: true });
    const inEditor = (name) => settings.locator(".editor-panel").getByRole("button", { name, exact: true });
    const mine = () => readFileSync(join(dir, "templates", "mine", "template.yaml"), "utf8");
    const before = mine();
    const hwnd = await settingsWindow(child.pid);
    await toFront(hwnd);
    await settings.getByRole("button", { name: "Buttons", exact: true }).click();
    await settings.waitForSelector(".editor");
    await change(settings, "Mine", H);
    await expect(key(settings)).toHaveText("H", TAKEN);

    programs.push((await openNotepad()).pid);
    await expect(onPanel("Map")).toBeVisible(TAKEN);
    await expect(settings.locator(".editor__other")).toHaveText(
      /^You are changing `mine\/?`\. The panel shows `v-rising\/?`\.$/,
      TAKEN,
    );
    await expect(question(settings, "mine"), "nobody chose it").toHaveCount(0);
    await expect(key(settings)).toHaveText("H");

    // The settings in front leave Notepad as the application in use.
    await toFront(hwnd);
    await save(settings).click();
    await expect(settings.locator(".editor__status")).toHaveText(
      /^Saved `mine\/?`\. The panel shows it when its turn comes\.$/,
      TAKEN,
    );
    expect(mine()).toBe(before.replace('keys: "m"', 'keys: "h"'));
    await expect(inEditor("Map"), "the section goes to the one on the panel").toBeVisible(TAKEN);
    await expect(onPanel("Map"), "and the panel keeps it").toBeVisible();

    // Its turn comes with another application, and what was saved is what it has.
    programs.push((await openCharmap()).pid);
    await expect(onPanel("Mine")).toBeVisible(TAKEN);
    await expect(inEditor("Mine")).toBeVisible(TAKEN);
    await inEditor("Mine").click();
    await expect(key(settings)).toHaveText("H");
  } finally {
    await plinth?.stop();
    for (const pid of programs) await kill(pid);
  }
});

/** The keys a Spanish keyboard has of its own, by their scan codes. AltGr is the right Alt, after 0xE0. */
const [ENYE, ORDINAL, CEDILLA, ISO, GRAVE, ACUTE, E, ALTGR] = [0x27, 0x29, 0x2b, 0x56, 0x1a, 0x28, 0x12, 0x138];

const section = (settings, name) =>
  settings.getByRole("navigation", { name: "Sections", exact: true }).getByRole("button", { name, exact: true });

test("the_keys_of_a_spanish_keyboard_are_captured", async ({ editor }) => {
  const spanish = await spanishKeyboard();
  try {
    const plinth = await editor();
    const { child, settingsPage: settings } = plinth;
    const before = text(plinth);
    await spanish.on(await settingsWindow(child.pid));
    // The names are asked for when the section opens.
    await section(settings, "Panel").click();
    await expect(settings.locator(".editor")).toHaveCount(0);
    await section(settings, "Buttons").click();
    await settings.waitForSelector(".editor");

    await test.step("each is read as it is written on the keyboard", async () => {
      for (const [code, shown] of [
        [ENYE, "Ñ"],
        [ORDINAL, "º"],
        [CEDILLA, "Ç"],
        // The two that wait for a letter to go over.
        [GRAVE, "`"],
        [ACUTE, "´"],
        [ISO, "<"],
      ]) {
        await change(settings, "Key", code);
        await expect(key(settings), shown).toHaveText(shown, TAKEN);
      }
      await shot(settings, "editor-spanish");
    });

    await test.step("AltGr with a key offers Ctrl + Alt", async () => {
      await change(settings, "Key", ALTGR, E);
      const note = settings.getByText("Plinth does not combine AltGr with another key.", { exact: true });
      await expect(note).toBeVisible(TAKEN);
      await expect(key(settings), "the key there was").toHaveText("<");
      await shot(settings, "editor-altgr");
      await settings.getByRole("button", { name: "Use Ctrl + Alt + E", exact: true }).click();
      await expect(key(settings)).toHaveText("Ctrl + Alt + E");
      await expect(note).toHaveCount(0);
    });

    await test.step("AltGr alone is the right Alt", async () => {
      await change(settings, "Key", ALTGR);
      await expect(key(settings)).toHaveText("Right Alt", TAKEN);
    });

    await test.step("the file has the name of the format", async () => {
      await change(settings, "Key", ISO);
      await expect(key(settings)).toHaveText("<", TAKEN);
      await save(settings).click();
      await expect.poll(() => text(plinth), TAKEN).toBe(before.replace('keys: "m"', 'keys: "iso"'));
    });
  } finally {
    await spanish.takeAway();
  }
});

test("what_windows_keeps_does_not_break_the_field", async ({ editor }) => {
  const { child, settingsPage: settings } = await editor();
  const hwnd = await settingsWindow(child.pid);
  // Another window for Alt+Tab to go to.
  const notepad = await openNotepad();
  const wait = async () => {
    await toFront(hwnd);
    await settings.locator(".editor-panel").getByRole("button", { name: "Key", exact: true }).click();
    await key(settings).click();
    await expect(key(settings)).toHaveText("Press the key…");
  };
  /**
   * The key is one of these, or it goes on waiting for one. The page of a test always believes it has the focus, so
   * it does not hear that another window came, which is what stops the waiting.
   */
  const isStill = async (...names) => {
    await expect(key(settings)).toHaveText(new RegExp(`^(${names.join("|")}|Press the key…)$`), TAKEN);
    if ((await key(settings).innerText()).startsWith("Press")) await key(settings).click();
  };
  /** The next key is taken alone: nothing stays held. */
  const takesTheNext = async (code, shown) => {
    await toFront(hwnd);
    await change(settings, "Key", code);
    await expect(key(settings)).toHaveText(shown, TAKEN);
  };
  try {
    await settings.evaluate(() => void (window.isTheSame = true));

    await test.step("Win opens the Start menu", async () => {
      await wait();
      await openStart();
      await closeStart();
      await toFront(hwnd);
      // Win alone is a key a template can have: Windows may let the window see it or not.
      await isStill("M", "Win");
      await takesTheNext(H, "H");
    });

    await test.step("Alt+Tab brings another window", async () => {
      await wait();
      await altTab({ holdMs: 500 });
      await toFront(hwnd);
      await isStill("H");
      await takesTheNext(X, "X");
    });

    expect(await settings.evaluate(() => window.isTheSame), "the window was not loaded again").toBe(true);
  } finally {
    await kill(notepad.pid);
  }
});

test("a_macro_made_in_the_editor_types_in_notepad", async ({ editor }) => {
  const plinth = await editor();
  const { page, settingsPage: settings } = plinth;
  const before = text(plinth);
  const does = (name) =>
    settings.getByRole("group", { name: "What it does", exact: true }).getByRole("button", { name, exact: true });
  const add = (name) =>
    settings.getByRole("group", { name: "Add a step", exact: true }).getByRole("button", { name, exact: true });
  const steps = settings.getByRole("list", { name: "Steps of the macro", exact: true }).getByRole("listitem");

  // The key it had, M, is the first step.
  await settings.locator(".editor-panel").getByRole("button", { name: "Key", exact: true }).click();
  await does("Macro").click();
  await expect(steps).toHaveCount(1);
  await expect(key(steps.nth(0))).toHaveText("M");
  await add("Wait").click();
  await expect(steps.nth(1).getByRole("spinbutton", { name: "Milliseconds to wait", exact: true })).toHaveValue("200");
  await add("Key").click();
  await expect(key(steps.nth(2))).toHaveText("Press the key…");
  await chord(H);
  await expect(key(steps.nth(2))).toHaveText("H", TAKEN);
  await expect(settings.locator(".macro-meter")).toContainText("3 of 16 steps");
  await expect(settings.locator(".macro-meter")).toContainText("200 of 3000 ms");
  await shot(settings, "editor-macro");

  expect(text(plinth), "nothing is written before it is saved").toBe(before);
  await save(settings).click();
  await expect(settings.locator(".editor__status")).toHaveText("Saved. The panel has it now.", TAKEN);
  expect(text(plinth)).toMatch(/wait_ms: 200\b/);

  // The settings go over the panel: it could not be pressed.
  await closeWindow(await settingsWindow(plinth.child.pid));
  const notepad = await openNotepad();
  try {
    const { x, y } = await centerOf(page, "Key");
    await click(x, y);
    await expect.poll(() => notepadText(notepad.hwnd), TAKEN).toBe("mh");
  } finally {
    await kill(notepad.pid);
  }
});

test("a_new_button_works", async ({ editor }) => {
  const plinth = await editor();
  const { page, settingsPage: settings } = plinth;
  const before = text(plinth);
  const small = settings.locator(".editor-panel");
  await small.locator(".editor-panel__page").getByRole("button", { name: "Add a button here", exact: true }).first().click();
  const name = settings.getByRole("textbox", { name: "Name", exact: true });
  await expect(name).toBeFocused();
  await expect(save(settings), "it has no name and does nothing").toBeDisabled();
  await name.fill("Fishing");
  await settings
    .getByRole("group", { name: "What it does", exact: true })
    .getByRole("button", { name: "Key", exact: true })
    .click();
  // It may be waiting already: pressed again, it would stop.
  if ((await key(settings).textContent()) !== "Press the key…") await key(settings).click();
  await expect(key(settings)).toHaveText("Press the key…");
  await chord(X);
  await expect(key(settings)).toHaveText("X", TAKEN);
  await expect(small.getByRole("button", { name: "Fishing", exact: true })).toBeVisible();
  await shot(settings, "editor-new-button");

  expect(text(plinth), "nothing is written before it is saved").toBe(before);
  await save(settings).click();
  await expect(settings.locator(".editor__status")).toHaveText("Saved. The panel has it now.", TAKEN);
  // Everything there was is still there, in its order, and the button is all there is more.
  const after = text(plinth).split("\n");
  const more = [...after];
  let from = 0;
  for (const line of before.split("\n")) {
    const at = more.indexOf(line, from);
    expect(at, `\`${line}\` stays`).not.toBe(-1);
    more.splice(at, 1);
    from = at;
  }
  expect(more.join("\n")).toMatch(/\bid: "?button_1\b/);
  expect(more.join("\n")).toContain("Fishing");

  // The settings go over the panel: it could not be pressed.
  await closeWindow(await settingsWindow(plinth.child.pid));
  const notepad = await openNotepad();
  try {
    const { x, y } = await centerOf(page, "Fishing");
    await click(x, y);
    await expect.poll(() => notepadText(notepad.hwnd), TAKEN).toBe("x");
  } finally {
    await kill(notepad.pid);
  }
});

/**
 * What is wrong with how the window is drawn, a line for each thing: what goes out of the window or of what
 * holds it, a text that is cut and is whole nowhere else, two things one over the other, and what scrolls and
 * should not. It runs in the page, so it only uses what is in it.
 */
function drawnWrong() {
  /** What may scroll, and which way. */
  const SCROLLS = {
    ".editor__tabs": "across",
    ".editor-list": "down",
    ".step-list": "down",
    ".key-picker__groups": "down",
  };
  const CONTROLS = 'button, input, select, textarea, [role="tab"]';
  const wrong = [];

  const scrollOf = (element) =>
    Object.entries(SCROLLS).find(([selector]) => element.matches(selector))?.[1] ?? null;
  const clips = (element) => {
    const { overflowX, overflowY } = getComputedStyle(element);
    return overflowX !== "visible" || overflowY !== "visible";
  };
  const isEllipsis = (element) => getComputedStyle(element).textOverflow === "ellipsis" && clips(element);
  const isSeen = (element) => {
    const { width, height } = element.getBoundingClientRect();
    return width > 1 && height > 1 && element.checkVisibility({ visibilityProperty: true });
  };
  const said = (text) => (text ?? "").replace(/\s+/g, " ").trim();
  const classOf = (element) => {
    const [first] = element.classList;
    return first === undefined ? element.tagName.toLowerCase() : `.${first}`;
  };
  const nameOf = (element) => {
    const label = element.getAttribute("aria-label") ?? element.labels?.[0]?.textContent;
    // What holds many things is called by its class alone.
    const own = element.matches(CONTROLS) || element.childElementCount === 0 ? element.textContent : "";
    const text = said(label ?? own).slice(0, 70);
    return text === "" ? classOf(element) : `${classOf(element)} «${text}»`;
  };
  /** What holds `element`, from the nearest: a dialog is over everything, and nothing around it cuts it. */
  const around = (element) => {
    const all = [];
    for (let one = element; one !== null && one !== document.body; one = one.parentElement) {
      all.push(one);
      if (one.tagName === "DIALOG") break;
    }
    return all;
  };

  const elements = [...document.body.querySelectorAll("*")].filter(
    (element) => element instanceof HTMLElement && isSeen(element) && element.closest("option") === null,
  );
  const things = elements
    .filter((element) => element.matches(CONTROLS))
    .map((element) => ({ element, box: element.getBoundingClientRect(), text: null, name: nameOf(element) }));
  const texts = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT);
  while (texts.nextNode()) {
    const node = texts.currentNode;
    const element = node.parentElement;
    const text = said(node.textContent);
    if (element === null || text === "" || element.closest("select, script, style") !== null || !isSeen(element)) continue;
    const range = document.createRange();
    range.selectNodeContents(node);
    const name = `the text «${text.slice(0, 70)}» of ${classOf(element)}`;
    for (const box of range.getClientRects()) things.push({ element, box, text, name });
  }

  // --- Out of the window, or of what holds it ---
  const page = { left: 0, top: 0, right: innerWidth, bottom: innerHeight };
  const px = (many) => `${Math.round(many * 10) / 10} px`;
  for (const { box, element, text, name } of things) {
    // What scrolls, or ends in an ellipsis, is not out that way.
    let freeAcross = false;
    let freeDown = false;
    const out = (limit, of, down) => {
      const over = [
        ...(freeAcross ? [] : [["left", limit.left - box.left, 0.5], ["right", box.right - limit.right, 0.5]]),
        ...(freeDown ? [] : [["top", limit.top - box.top, down], ["bottom", box.bottom - limit.bottom, down]]),
      ];
      const most = over.filter(([, by, least]) => by > least);
      if (most.length > 0) wrong.push(`${name} goes out of ${of}: ${most.map(([side, by]) => `${side} ${px(by)}`).join(", ")}`);
      return most.length > 0;
    };
    let isOut = false;
    for (const holder of around(element)) {
      if (holder === element && text === null) continue;
      if (isEllipsis(holder)) freeAcross = true;
      const way = scrollOf(holder);
      if (way === "across") freeAcross = true;
      if (way === "down") freeDown = true;
      const isControl = holder.matches(CONTROLS);
      if (!isControl && !clips(holder)) continue;
      // The box of a text is taller than its letters, which is no matter but in a control, of a height of its own.
      isOut = out(holder.getBoundingClientRect(), nameOf(holder), isControl || text === null ? 0.5 : 2);
      // Once is enough: what is around it says the same.
      if (isOut) break;
    }
    if (!isOut) out(page, "the window", text === null ? 0.5 : 2);
  }

  // --- What is cut, and what scrolls ---
  const isShort = (element) => isEllipsis(element) && element.scrollWidth > element.clientWidth;
  /** Everything that is read whole in the card or in the list, or in the title of something. */
  const whole = [
    ...[...document.querySelectorAll("[title]")].map((element) => element.getAttribute("title")),
    ...elements
      .filter((element) => element.closest(".editor-card, .editor-list") !== null)
      .filter((element) => !around(element).some((one) => isShort(one)))
      .filter((element) => ![...element.querySelectorAll("*")].some(isShort))
      // The choices of a list that is closed are not read.
      .map((element) => (element.querySelector("select") !== null || element.matches("select") ? null : element.textContent)),
  ].map((text) => said(text).toLowerCase());
  const isWhole = (text) => whole.some((one) => one.includes(said(text).toLowerCase()));

  const root = document.documentElement;
  if (root.scrollWidth > root.clientWidth || root.scrollHeight > root.clientHeight) wrong.push("the page scrolls");
  for (const element of elements) {
    if (element.matches("input, select") || !clips(element)) continue;
    const way = scrollOf(element);
    const { overflowX, overflowY } = getComputedStyle(element);
    for (const [direction, over, overflow] of [
      ["across", element.scrollWidth - element.clientWidth, overflowX],
      ["down", element.scrollHeight - element.clientHeight, overflowY],
    ]) {
      if (over <= 0 || way === direction || overflow === "visible") continue;
      if (direction === "across" && isEllipsis(element)) {
        if (!isWhole(element.textContent ?? "")) wrong.push(`${nameOf(element)} ends in an ellipsis by ${over} px, and is whole nowhere`);
      } else if (overflow === "auto" || overflow === "scroll") {
        wrong.push(`${nameOf(element)} scrolls ${direction}, by ${over} px`);
      } else if (over > 1) {
        // A pixel may be the rounding of its box.
        wrong.push(`${nameOf(element)} cuts what is in it ${direction}, by ${over} px`);
      }
    }
  }

  // What is in a field has no box of its own to be measured.
  const pen = document.createElement("canvas").getContext("2d");
  for (const field of elements) {
    if (field instanceof HTMLSelectElement) {
      const text = field.selectedOptions[0]?.text ?? "";
      // The same one, as wide as what it shows.
      const alone = field.cloneNode();
      alone.append(new Option(text));
      alone.removeAttribute("id");
      alone.style.cssText = "position: absolute; width: auto; max-width: none; flex: none";
      field.after(alone);
      const { width } = alone.getBoundingClientRect();
      alone.remove();
      const over = width - field.getBoundingClientRect().width;
      if (over > 0.5 && !isWhole(text)) wrong.push(`${nameOf(field)} cuts its choice «${text}» by ${px(over)}`);
    } else if (field instanceof HTMLInputElement) {
      const text = field.value || field.placeholder;
      const { font, paddingLeft, paddingRight } = getComputedStyle(field);
      pen.font = font;
      const over = pen.measureText(text).width - (field.clientWidth - parseFloat(paddingLeft) - parseFloat(paddingRight));
      if (over > 0.5 && !isWhole(text)) wrong.push(`${nameOf(field)} cuts «${text}» by ${px(over)}`);
    }
  }

  // --- One over the other ---
  const inSight = things.flatMap((thing) => {
    let { left, top, right, bottom } = thing.box;
    // What a list holds is compared with the rest of it as if all of it were in sight.
    let list = null;
    for (const holder of around(thing.element)) {
      if (scrollOf(holder) !== null) list ??= { of: holder, box: { left, top, right, bottom } };
      if ((holder === thing.element && thing.text === null) || !clips(holder)) continue;
      const box = holder.getBoundingClientRect();
      left = Math.max(left, box.left);
      top = Math.max(top, box.top);
      right = Math.min(right, box.right);
      bottom = Math.min(bottom, box.bottom);
    }
    const sight = right > left && bottom > top ? { left, top, right, bottom } : null;
    return sight === null && list === null ? [] : [{ ...thing, sight, list }];
  });
  inSight.forEach((one, index) => {
    for (const other of inSight.slice(index + 1)) {
      if (one.element.contains(other.element) || other.element.contains(one.element)) continue;
      // What is under a dialog is under all of it.
      if (one.element.closest("dialog") !== other.element.closest("dialog")) continue;
      const isInOneList = one.list !== null && one.list.of === other.list?.of;
      const [a, b] = isInOneList ? [one.list?.box, other.list?.box] : [one.sight, other.sight];
      if (!a || !b) continue;
      const across = Math.min(a.right, b.right) - Math.max(a.left, b.left);
      const down = Math.min(a.bottom, b.bottom) - Math.max(a.top, b.top);
      // The lines of two texts may touch.
      if (across > 1 && down > (one.text === null && other.text === null ? 1 : 3)) {
        wrong.push(`${one.name} and ${other.name} are one over the other, ${px(across)} × ${px(down)}`);
      }
    }
  });
  return [...new Set(wrong)];
}

/** A macro of sixteen steps of every kind, and a button of two states with its name and its keys in two languages. */
const WHOLE = `schema_version: "1.0"
metadata: { game: "Desktop", version: "real-panel", author: "plinth" }
pages:
  - id: first
    components:
      - id: combo
        position: { row: 0, col: 0 }
        label: "Combo"
        steps:
          - { keys: "k" }
          - { keys: "ctrl+shift+alt+pagedown", hold_ms: 500 }
          - { wait_ms: 200 }
          - { action: "app.next_page" }
          - { keys: ["ctrl+c", "ctrl+v"] }
          - { keys: "printscreen", hold_ms: 400 }
          - { action: "app.open_folder:tools" }
          - { wait_ms: 200 }
          - { keys: "volumedown" }
          - { keys: "rshift", hold_ms: 200 }
          - { action: "app.go_to_page:second" }
          - { keys: "ctrl+shift+numenter" }
          - { wait_ms: 100 }
          - { keys: "f13", hold_ms: 100 }
          - { keys: "tab" }
          - { action: "app.back" }
      - id: full_screen
        position: { row: 0, col: 1 }
        keys: { en: "f11", es: "ctrl+f11" }
        label: { en: "Full screen", es: "Pantalla completa" }
        show:
          source: self.toggle
          states:
            - value: on
              label: { en: "Exit full screen", es: "Salir de pantalla completa" }
              keys: "ctrl+shift+f11"
            - value: off
      - { id: open_tools, position: { row: 1, col: 0 }, action: "app.open_folder:tools", label: "Tools" }
  - id: second
    components:
      - { id: other, position: { row: 0, col: 0 }, keys: "n", label: "Other" }
folders:
  - id: tools
    name: "Tools"
    pages:
      - id: main
        components:
          - { id: tools_back, position: { row: 0, col: 0 }, action: "app.back", label: "Back" }
sidebar:
  default_side: right
  components:
    - { id: lock, position: { row: 0, col: 0 }, action: "app.toggle_lock", label: "Lock" }
`;

/** Displays where the settings open as large as they are made, with their title and the taskbar. */
const ROOMS = [[1280, 800], [1280, 960], [1280, 1024], [1440, 900], [1600, 900], [1600, 1200], [1920, 1080]];

/** Gives the display one of `ROOMS`, the first it has. */
async function makeRoom() {
  for (const [width, height] of ROOMS) {
    const isMade = await setResolution(width, height).then(() => true, () => false);
    if (isMade) return;
  }
  throw new Error("the display has none of the sizes where the settings fit");
}

for (const [language, tag, title] of [
  ["de-DE", "de", "Plinth-Einstellungen"],
  ["ru-RU", "ru", "Настройки Plinth"],
  ["ja-JP", "ja", "Plinth の設定"],
]) {
  test(`the_editor_fits_with_the_letters_of_windows in ${tag}`, async () => {
    const before = await resolution();
    let plinth;
    try {
      if (before.width < ROOMS[0][0] || before.height < ROOMS[0][1]) await makeRoom();
      plinth = await startPlinth({
        template: TEMPLATE,
        files: { "templates/whole.yaml": WHOLE },
        prefs: { last_template: "whole.yaml" },
        settings: true,
        language,
      });
      const { settingsPage: settings } = plinth;
      const hwnd = await settingsWindow(plinth.child.pid, title);
      await toFront(hwnd);
      // Nothing is looked for by its text: it is in another language.
      await expect(settings.locator("html")).toHaveAttribute("lang", tag);
      await settings.locator(".settings-window__menu button").nth(1).click();
      await expect(settings.locator(".editor-card")).toBeVisible();
      await expect
        .poll(() => settings.evaluate(() => ({ width: innerWidth, height: innerHeight })), TAKEN)
        .toEqual({ width: 1040, height: 660 });

      const choose = (id) => settings.locator(`.editor-panel [data-button="${id}"]`).click();
      const look = async (state, name) => {
        await settings.evaluate(async () => {
          await document.fonts.ready;
          await new Promise((done) => requestAnimationFrame(() => requestAnimationFrame(done)));
        });
        await shot(settings, `editor-${tag}-${name}`);
        expect.soft(await settings.evaluate(drawnWrong), `${tag}: ${state}`).toEqual([]);
      };

      await test.step("a macro of sixteen steps with something wrong", async () => {
        await choose("combo");
        await expect(settings.locator(".step-row")).toHaveCount(16);
        // It takes too long now, and Plinth says so in its language.
        await settings.locator(".step-row input").first().fill("2500");
        await expect(settings.locator(".editor-card .editor__problem")).toBeVisible(TAKEN);
        await expect(settings.locator(".editor__foot [role=alert]")).toBeVisible();
        await look("a macro of sixteen steps with something wrong", "macro");
        await settings.locator(".editor__foot button").first().click();
        await expect(settings.locator(".editor__foot [role=alert]")).toHaveCount(0);
      });

      await test.step("a button of two states with a name in another language", async () => {
        await choose("full_screen");
        await expect(settings.locator(".editor-card__faces li")).toHaveCount(2);
        // What it says of its name and of its keys.
        await expect(settings.locator(".editor-card > .editor__hint")).toHaveCount(2);
        await look("a button of two states with a name in another language", "states");
      });

      await test.step("the question of the changes that are not saved", async () => {
        await choose("open_tools");
        await settings.locator(".editor__name").fill("Workshop");
        await expect(settings.locator(".editor__save")).toBeEnabled();
        await pressClose(hwnd);
        await expect(settings.locator(".unsaved-dialog[open]")).toBeVisible(TAKEN);
        await look("the question of the changes that are not saved", "question");
      });
    } finally {
      await plinth?.stop();
      await setResolution(before.width, before.height);
    }
  });
}
