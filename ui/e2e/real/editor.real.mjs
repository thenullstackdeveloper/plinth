import { readdirSync, readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

import { expect, test as base } from "@playwright/test";

import { centerOf, EXE, shot, startPlinth } from "./plinth.mjs";
import {
  chord,
  click,
  closeWindow,
  kill,
  notepadText,
  openCharmap,
  openNotepad,
  settingsWindow,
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
