import { existsSync, mkdirSync, mkdtempSync, readdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { basename, dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

import { expect, test as base } from "@playwright/test";

import { drawnWrong } from "../drawnWrong.ts";
import { dotsIn } from "../radar.ts";
import { centerOf, DATA_ROOT, EXE, shot, startPlinth } from "./plinth.mjs";
import { atRest, wrapped } from "./settingsSize.mjs";
import {
  altTab,
  chord,
  click,
  closeDialogs,
  closeStart,
  closeWindow,
  fileDialog,
  internationalKeyboard,
  isMinimized,
  kill,
  minimize,
  notepadText,
  openCharmap,
  openNotepad,
  openStart,
  panelIsVisible,
  pickFile,
  resolution,
  setResolution,
  settingsWindow,
  spanishKeyboard,
  toFront,
  undelete,
} from "./windows.mjs";

const TEMPLATE = fileURLToPath(new URL("./panel", import.meta.url));
const NIEBLA = fileURLToPath(new URL("../../../crates/plinth-tauri/tests/reference/niebla", import.meta.url));
const NIGHT_SHIFT = fileURLToPath(new URL("../../../crates/plinth-tauri/bundled-templates/desktop", import.meta.url));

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
  await expect(settings.locator(".editor__status")).toHaveText("Saved. The panel has it now.");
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
  await expect(settings.locator(".editor__status")).toHaveText("Saved. The panel has it now.");
  const after = await ask("render_state");
  expect([after.view.key, after.locked]).toEqual(["root/second", true]);
  expect(after.generation).toBe(before.generation + 1);
  // And it is what is drawn.
  await expect(page.getByRole("button", { name: "Other", exact: true })).toBeVisible();
});

test("a locked panel saved without its lock is unlocked, and the tray and the settings say so", async ({ editor }) => {
  const plinth = await editor();
  const { page, settingsPage: settings } = plinth;
  const ask = (cmd, args) => page.evaluate(([cmd, args]) => window.__TAURI_INTERNALS__.invoke(cmd, args), [cmd, args]);
  const inTray = async () => [...new Set((await plinth.trayTemplates()).map(({ enabled }) => enabled))];
  const picker = settings.getByRole("combobox", { name: "Template", exact: true });
  const { view } = await ask("render_state");
  await ask("press", { componentId: "lock", viewKey: view.key });
  await expect.poll(inTray, TAKEN).toEqual([false]);
  await expect(picker).toBeDisabled(TAKEN);

  await settings.locator(".editor-panel").getByRole("button", { name: "Lock", exact: true }).click();
  await settings.getByRole("button", { name: "Remove the button", exact: true }).click();
  await save(settings).click();
  await expect(settings.locator(".editor__status")).toHaveText("Saved. The panel has it now.");
  expect((await ask("render_state")).locked).toBe(false);
  await expect.poll(inTray, TAKEN).toEqual([true]);
  await expect(picker).toBeEnabled(TAKEN);
});

test("a draft of a template with large pictures is checked in time", async ({ editor }) => {
  const { settingsPage: settings } = await editor(NIEBLA);
  const times = await settings.evaluate(async () => {
    const { invoke } = window.__TAURI_INTERNALS__;
    const { key, revision, template } = await invoke("open_editor");
    const all = [];
    for (let turn = 0; turn < 5; turn += 1) {
      const from = performance.now();
      const problem = await invoke("check_edit", { key, revision, base: revision, draft: template });
      if (problem !== null) throw new Error(problem.message);
      all.push(Math.round(performance.now() - from));
    }
    return all;
  });
  console.log(`check_edit with niebla: ${times.join(", ")} ms`);
  // Over this, the pictures would have to be kept while the template is open.
  expect(Math.min(...times)).toBeLessThan(150);
});

test("a template with large pictures is opened in time, with those of its buttons and what is behind them", async ({ editor }) => {
  const { settingsPage: settings } = await editor(NIEBLA);
  const { times, bytes, behind } = await settings.evaluate(async () => {
    const times = [];
    let [bytes, behind] = [0, 0];
    for (let turn = 0; turn < 5; turn += 1) {
      const from = performance.now();
      const { images, template } = await window.__TAURI_INTERNALS__.invoke("open_editor");
      times.push(Math.round(performance.now() - from));
      bytes = Object.values(images).reduce((all, { uri }) => all + uri.length, 0);
      behind = images[template.panelBackground?.path]?.uri.length ?? 0;
    }
    return { times, bytes, behind };
  });
  console.log(`open_editor with niebla: ${times.join(", ")} ms, ${Math.round(bytes / 1024)} KB of pictures, ${Math.round(behind / 1024)} KB of them behind the panel`);
  // Its mist, which is most of it, goes in letters: four for each three bytes.
  const mist = readFileSync(join(NIEBLA, "images", "mist.webp")).length;
  expect(behind).toBeGreaterThan((mist * 4) / 3);
  expect(bytes).toBeGreaterThan(behind);
  expect(Math.min(...times)).toBeLessThan(1_000);
});

test("night_shift_is_opened_in_time", async ({ editor }) => {
  // The one most will change, with a picture that moves in each key and one behind them all.
  const { settingsPage: settings } = await editor(NIGHT_SHIFT);
  const { times, bytes, count } = await settings.evaluate(async () => {
    const times = [];
    let [bytes, count] = [0, 0];
    for (let turn = 0; turn < 5; turn += 1) {
      const from = performance.now();
      const { images } = await window.__TAURI_INTERNALS__.invoke("open_editor");
      times.push(Math.round(performance.now() - from));
      count = Object.keys(images).length;
      bytes = Object.values(images).reduce((all, { uri }) => all + uri.length, 0);
    }
    return { times, bytes, count };
  });
  console.log(`open_editor with Night Shift: ${times.join(", ")} ms, ${count} pictures of ${Math.round(bytes / 1024)} KB`);
  // All of them are there, in letters: four for each three bytes.
  const folder = join(NIGHT_SHIFT, "images");
  const all = readdirSync(folder).reduce((sum, name) => sum + readFileSync(join(folder, name)).length, 0);
  expect(bytes).toBeGreaterThan(all);
  expect(Math.min(...times)).toBeLessThan(1_000);
});

/** The look of the button `name`, and the list of icons for it. */
async function openIcons(settings, name) {
  await settings.locator(".editor-panel").getByRole("button", { name, exact: true }).click();
  await settings.getByRole("tab", { name: /^Look/ }).click();
  await settings.getByRole("group", { name: "Icon", exact: true }).getByRole("button", { name: "Choose…", exact: true }).click();
  const icons = settings.getByRole("dialog", { name: "Choose an icon", exact: true });
  await expect(icons).toBeVisible();
  await expect(icons.getByRole("searchbox")).toBeFocused();
  return icons;
}

test("the_icon_chosen_is_on_the_panel", async ({ editor }) => {
  const plinth = await editor();
  const { page, settingsPage: settings } = plinth;
  const before = text(plinth);
  const onPanel = page.getByRole("button", { name: "Key", exact: true }).locator(".plinth-button__icon--mask");
  await expect(onPanel).toHaveCount(0);

  const icons = await openIcons(settings, "Key");
  await icons.getByRole("searchbox").fill("swords");
  await icons.getByRole("button", { name: "lucide:swords", exact: true }).click();
  await expect(icons).toHaveCount(0);
  const small = settings.locator(".editor-panel").getByRole("button", { name: "Key", exact: true }).locator(".editor-icon");
  await expect(small).toHaveCount(1);
  await shot(settings, "editor-icon");
  expect(text(plinth), "nothing is written before it is saved").toBe(before);
  await expect(onPanel, "nor does the panel change").toHaveCount(0);

  await save(settings).click();
  await expect(settings.locator(".editor__status")).toHaveText("Saved. The panel has it now.", TAKEN);
  await expect(onPanel).toHaveCount(1);
  const mask = (one) => one.evaluate((icon) => getComputedStyle(icon).maskImage);
  expect(await mask(onPanel), "it is the same drawing").toBe(await mask(small));
  // Only its line has changed, with everything it had.
  const [was, is] = [before.split("\n"), text(plinth).split("\n")];
  expect(is.filter((line) => !was.includes(line))).toEqual([expect.stringMatching(/id: key,.*icon: "?lucide:swords"?/)]);
  expect(is).toHaveLength(was.length);

  await settings.getByRole("button", { name: "Undo", exact: true }).click();
  await save(settings).click();
  await expect(onPanel).toHaveCount(0);
  expect(text(plinth), "the file is as it was").toBe(before);
});

test("the window answers with every icon in the list", async ({ editor }) => {
  const { settingsPage: settings } = await editor();
  const icons = await openIcons(settings, "Key");
  const { many, took, frame } = await settings.evaluate(async () => {
    const list = document.querySelector(".icon-picker__icons");
    const { total } = await window.__TAURI_INTERNALS__.invoke("find_icons", { query: "", from: 0 });
    const next = () => new Promise((done) => requestAnimationFrame(done));
    const from = performance.now();
    while (list.querySelectorAll("button").length < total && performance.now() - from < 60_000) {
      list.scrollTo(0, list.scrollHeight);
      await next();
    }
    const took = Math.round(performance.now() - from);
    // How long the longest frame takes while it goes back to the top.
    let frame = 0;
    let last = performance.now();
    for (let turn = 0; turn < 30; turn += 1) {
      list.scrollBy(0, -list.scrollHeight / 30);
      await next();
      frame = Math.max(frame, performance.now() - last);
      last = performance.now();
    }
    return { many: list.querySelectorAll("button").length, took, frame: Math.round(frame) };
  });
  console.log(`${many} icons in ${took} ms, the longest frame ${frame} ms`);
  expect(many).toBe(6331);
  const from = Date.now();
  await icons.getByRole("searchbox").fill("crossed swords");
  await expect(icons.getByRole("button", { name: "game:lorc/crossed-swords", exact: true })).toBeVisible();
  await expect(icons.getByRole("button", { name: "lucide:swords", exact: true })).toHaveCount(0);
  const answered = Date.now() - from;
  console.log(`a search with all of them there: ${answered} ms`);
  expect(answered).toBeLessThan(2_000);
});

/** Opens the colour `colour` of the button `name`, and gives what changes it. */
async function openColour(settings, name, colour) {
  await settings.locator(".editor-panel").getByRole("button", { name, exact: true }).click();
  await settings.getByRole("tab", { name: /^Look/ }).click();
  await settings.locator(".colour-list__one", { hasText: new RegExp(`^\\s*${colour}`) }).click();
  const field = settings.getByRole("dialog", { name: colour, exact: true });
  await expect(field).toBeVisible();
  return field;
}
const closeColour = async (field) => {
  await field.getByRole("button", { name: "Close", exact: true }).click();
  await expect(field).toHaveCount(0);
};
const behind = (one) => one.evaluate((button) => getComputedStyle(button).backgroundColor);

test("a_colour_is_on_the_panel_after_saving", async ({ editor }) => {
  const plinth = await editor();
  const { page, settingsPage: settings } = plinth;
  const before = text(plinth);
  const onPanel = page.getByRole("button", { name: "Key", exact: true });
  const small = settings.locator(".editor-panel").getByRole("button", { name: "Key", exact: true });
  const asItWas = await behind(onPanel);
  await expect.poll(() => behind(small), "both have the colours of the template").toBe(asItWas);

  const field = await openColour(settings, "Key", "Background");
  const code = field.getByRole("textbox", { name: "Code", exact: true });
  await code.fill("#1B4D3E");
  await code.blur();
  await closeColour(field);
  await expect.poll(() => behind(small)).toBe("rgb(27, 77, 62)");
  await shot(settings, "editor-colour");
  expect(text(plinth), "nothing is written before it is saved").toBe(before);
  expect(await behind(onPanel), "nor does the panel change").toBe(asItWas);

  await save(settings).click();
  await expect(settings.locator(".editor__status")).toHaveText("Saved. The panel has it now.", TAKEN);
  await expect.poll(() => behind(onPanel), TAKEN).toBe("rgb(27, 77, 62)");
  // Only its line has changed, with everything it had.
  const [was, is] = [before.split("\n"), text(plinth).split("\n")];
  expect(is.filter((line) => !was.includes(line))).toEqual([
    expect.stringMatching(/id: key,.*style: \{ ?"?color\.button\.background\.rest"?: "#1b4d3e" ?\}/),
  ]);
  expect(is).toHaveLength(was.length);

  await settings.getByRole("button", { name: "Undo", exact: true }).click();
  await save(settings).click();
  await expect.poll(() => behind(onPanel), TAKEN).toBe(asItWas);
  expect(text(plinth), "the file is as it was").toBe(before);
});

test("the_panel_changes_its_theme_after_saving", async ({ editor }) => {
  const plinth = await editor();
  const { page, settingsPage: settings } = plinth;
  const before = text(plinth);
  const key = page.getByRole("button", { name: "Key", exact: true });
  const small = settings.locator(".editor-panel").getByRole("button", { name: "Key", exact: true });
  const said = settings.locator(".editor__status");
  const pane = settings.getByRole("region", { name: "Pages and folders", exact: true });
  const theme = (name) => pane.getByRole("radio", { name, exact: true });
  // Saving draws the page anew: between the old one and the new one there is no button to look at.
  const onPanel = () => behind(key).catch(() => null);
  const asItWas = await behind(key);
  await expect.poll(() => behind(small), "both have the colours of the template").toBe(asItWas);

  await settings.getByRole("button", { name: "Pages", exact: true }).click();
  await pane.getByRole("treeitem", { name: /^The whole template/ }).click();
  await expect(theme("Plinth")).toBeChecked();
  await theme("Neon").click();
  await expect(theme("Neon")).toBeChecked();
  await expect.poll(() => behind(small), TAKEN).toBe("rgba(5, 6, 10, 0.85)");
  await shot(settings, "editor-theme");
  expect(text(plinth), "nothing is written before it is saved").toBe(before);
  expect(await behind(key), "nor does the panel change").toBe(asItWas);

  await save(settings).click();
  await expect(said).toHaveText("Saved. The panel has it now.", TAKEN);
  await expect.poll(onPanel, TAKEN).toBe("rgba(5, 6, 10, 0.85)");
  await shot(page, "panel-theme");
  // A line more, at its end, with the end of the others.
  const end = before.includes("\r\n") ? "\r\n" : "\n";
  expect(text(plinth)).toBe(`${before}theme: "neon"${end}`);

  // Chosen and not undone, the one of Plinth takes the line away: the file is as it was.
  await theme("Plinth").click();
  await expect(save(settings)).toBeEnabled(TAKEN);
  await save(settings).click();
  await expect.poll(onPanel, TAKEN).toBe(asItWas);
  await expect(said).toHaveText("Saved. The panel has it now.", TAKEN);
  expect(text(plinth)).toBe(before);
  await settings.getByRole("button", { name: "Undo", exact: true }).click();
  await expect(theme("Neon")).toBeChecked();
  await expect(save(settings)).toBeEnabled(TAKEN);
  await save(settings).click();
  await expect.poll(onPanel, TAKEN).toBe("rgba(5, 6, 10, 0.85)");
});

test("a_dressed_sidebar_is_on_the_panel_after_saving", async ({ editor }) => {
  const plinth = await editor();
  const { page, settingsPage: settings } = plinth;
  const before = text(plinth);
  const ended = endOf(plinth);
  const sidebar = page.locator(".sidebar");
  const onPanel = (name) => sidebar.getByRole("button", { name, exact: true });
  const small = (name) => settings.locator(".editor-panel__sidebar").getByRole("button", { name, exact: true });
  const asItWas = { Lock: await behind(onPanel("Lock")), Quit: await behind(onPanel("Quit")) };
  expect(asItWas.Quit, "it starts red").toBe("rgb(178, 58, 72)");

  for (const [name, colour] of [
    ["Lock", "#1B4D3E"],
    ["Quit", "#203050"],
  ]) {
    const field = await openColour(settings, name, "Background");
    const code = field.getByRole("textbox", { name: "Code", exact: true });
    await code.fill(colour);
    await code.blur();
    await closeColour(field);
  }
  const wanted = { Lock: "rgb(27, 77, 62)", Quit: "rgb(32, 48, 80)" };
  for (const [name, colour] of Object.entries(wanted)) await expect.poll(() => behind(small(name)), name).toBe(colour);
  await shot(settings, "editor-sidebar");
  expect(text(plinth), "nothing is written before it is saved").toBe(before);
  expect(await behind(onPanel("Quit")), "nor does the panel change").toBe(asItWas.Quit);

  await save(settings).click();
  await expect(settings.locator(".editor__status")).toHaveText("Saved. The panel has it now.", TAKEN);
  for (const [name, colour] of Object.entries(wanted)) await expect.poll(() => behind(onPanel(name)), { ...TAKEN, message: name }).toBe(colour);
  await shot(page, "panel-sidebar");
  // Only their lines have changed.
  const [was, is] = [before.split("\n"), text(plinth).split("\n")];
  expect(is.filter((line) => !was.includes(line))).toEqual([
    expect.stringMatching(/id: lock,.*color\.button\.background\.rest"?: "#1b4d3e"/),
    expect.stringMatching(/id: quit,.*color\.button\.background\.rest"?: "#203050"/),
  ]);
  expect(is).toHaveLength(was.length);

  // However it looks, it asks, and the button that closes is as ever.
  await onPanel("Quit").click();
  const asked = page.getByRole("alertdialog", { name: "Quit Plinth?", exact: true });
  await expect(asked).toBeVisible();
  expect(await behind(asked.getByRole("button", { name: "Quit", exact: true }))).toBe(asItWas.Quit);
  // It takes no answer for the time of a double tap.
  await page.waitForTimeout(400);
  await asked.getByRole("button", { name: "Cancel", exact: true }).click();
  await expect(asked).toHaveCount(0);
  expect(ended()).toBeNull();

  const undo = settings.getByRole("button", { name: "Undo", exact: true });
  await undo.click();
  await undo.click();
  await save(settings).click();
  for (const [name, colour] of Object.entries(asItWas)) await expect.poll(() => behind(onPanel(name)), { ...TAKEN, message: name }).toBe(colour);
  expect(text(plinth), "the file is as it was").toBe(before);
});

test("the_colour_is_picked_with_the_keyboard", async ({ editor }) => {
  const [SPACE, ENTER, LEFT, DOWN] = [0x39, 0x1c, 0x14b, 0x150];
  const { settingsPage: settings } = await editor();
  const field = await openColour(settings, "Key", "Background");
  const picker = field.locator('input[type="color"]');
  const before = await picker.inputValue();
  await picker.focus();
  // The picker is a window of WebView2, that only real keys reach: it opens, it is moved about, and it is accepted.
  await chord(SPACE);
  for (let time = 0; time < 5; time += 1) {
    await chord(LEFT);
    await chord(DOWN);
  }
  await shot(settings, "editor-colour-picker");
  await chord(ENTER);
  await expect.poll(() => picker.inputValue(), TAKEN).not.toBe(before);
  const picked = await picker.inputValue();
  await expect(field.getByRole("textbox", { name: "Code", exact: true })).toHaveValue(picked);
  await expect(picker, "the focus is where it was").toBeFocused();
  await closeColour(field);
  // All of it is one change.
  await settings.getByRole("button", { name: "Undo", exact: true }).click();
  await expect(settings.getByRole("button", { name: "Undo", exact: true })).toBeDisabled();
});

test("the colours of a template with large pictures are answered in time", async ({ editor }) => {
  const { settingsPage: settings } = await editor(NIEBLA);
  const { times, buttons } = await settings.evaluate(async () => {
    const { invoke } = window.__TAURI_INTERNALS__;
    const { key, revision, template } = await invoke("open_editor");
    const times = [];
    let buttons = 0;
    for (let turn = 0; turn < 20; turn += 1) {
      const from = performance.now();
      const looks = await invoke("look_edit", { key, revision, base: revision, draft: template });
      times.push(Math.round(performance.now() - from));
      buttons = looks.buttons.length;
    }
    return { times, buttons };
  });
  console.log(`look_edit with niebla: ${times.join(", ")} ms, ${buttons} looks`);
  expect(buttons).toBeGreaterThan(0);
  // It is asked while a colour is dragged: the usual one has to come before the eye sees that it waits.
  expect(times.sort((a, b) => a - b)[10]).toBeLessThan(100);
});

/** A picture that is over 2048 across, with its size as Plinth says it, and one that is of 1024 at most already, from the repository. */
const PHOTO = fileURLToPath(new URL("../../../docs/images/settings.png", import.meta.url));
// After the name of the format and that of its header.
const [PHOTO_WIDTH, PHOTO_HEIGHT] = [16, 20].map((at) => readFileSync(PHOTO).readUInt32BE(at));
const PHOTO_SIZE = `${PHOTO_WIDTH} × ${PHOTO_HEIGHT}`;
const BONFIRE = join(NIEBLA, "images", "bonfire.webp");

/** Chooses the file `path` in the dialog that `open` brings, as a person does. */
async function choosePicture({ child }, path, open) {
  try {
    const opening = open();
    // It may not end until the dialog has closed, and a failure of the dialog is told first.
    opening.catch(() => {});
    await pickFile((await fileDialog(child.pid)).hwnd, path);
    return await opening;
  } finally {
    // Plinth does not end with one open.
    await closeDialogs(child.pid);
  }
}

/** Puts the picture `path` as the image of the button `name`. */
async function putPicture(plinth, name, path) {
  const { settingsPage: settings } = plinth;
  await settings.locator(".editor-panel").getByRole("button", { name, exact: true }).click();
  await settings.getByRole("tab", { name: /^Look/ }).click();
  const row = settings.getByRole("group", { name: "Image", exact: true });
  await choosePicture(plinth, path, () => row.getByRole("button", { name: "Choose…", exact: true }).click());
  await expect(row.getByRole("button", { name: "Remove the image", exact: true })).toBeEnabled(TAKEN);
}

/** The size of the image that fills the button `name` of the panel, once it is drawn. */
const filling = (page, name) =>
  page.getByRole("button", { name, exact: true }).evaluate((button) => {
    const image = button.querySelector("img");
    return image?.complete ? [image.naturalWidth, image.naturalHeight] : null;
  });

test("a_picture_is_on_the_panel_after_saving", async ({ editor }) => {
  const plinth = await editor();
  const { page, settingsPage: settings, dir } = plinth;
  const before = text(plinth);
  const photo = readFileSync(PHOTO);
  const images = join(dir, "templates", "panel", "images");
  await putPicture(plinth, "Key", PHOTO);
  await expect(settings.locator(".editor-card")).toContainText(PHOTO_SIZE);
  await shot(settings, "editor-picture");
  expect(text(plinth), "nothing is written before it is saved").toBe(before);
  expect(existsSync(images), "nor is the picture").toBe(false);
  expect(await filling(page, "Key")).toBeNull();

  await save(settings).click();
  await expect(settings.locator(".editor__status")).toHaveText("Saved. The panel has it now.", TAKEN);
  await expect.poll(() => filling(page, "Key"), TAKEN).toEqual([1024, expect.any(Number)]);
  // As tall as its shape asks for: which way the last line goes says nothing.
  expect(Math.abs((await filling(page, "Key"))[1] - (1024 * PHOTO_HEIGHT) / PHOTO_WIDTH)).toBeLessThan(1);
  await shot(page, "panel-picture");
  // It is a JPEG now, and its name says so.
  expect(readdirSync(images)).toEqual([expect.stringMatching(/^settings\.jpe?g$/)]);
  expect(readFileSync(PHOTO).equals(photo), "the one of the user is as it was").toBe(true);
  expect(text(plinth)).toMatch(/id: key,.*image: "?images\/settings\.jpe?g"?/);

  await settings.getByRole("button", { name: "Undo", exact: true }).click();
  await save(settings).click();
  await expect.poll(() => filling(page, "Key"), TAKEN).toBeNull();
  expect(text(plinth), "the file is as it was").toBe(before);
  expect(readdirSync(images), "what is not used stays").toHaveLength(1);
});

/** What the panel, or its page, has behind it, with how it covers it; null for nothing. */
const behindIt = (page, selector) =>
  page
    .locator(selector)
    .first()
    .evaluate((one) => {
      const { backgroundImage, backgroundSize } = getComputedStyle(one);
      return backgroundImage === "none" ? null : { kind: /^url\("data:(image\/[a-z+]+);/.exec(backgroundImage)?.[1], size: backgroundSize };
    })
    // Saving draws the page anew: between the old one and the new one there is none to look at.
    .catch(() => "nothing yet");

test("the_background_is_drawn_after_saving", async ({ editor }) => {
  const plinth = await editor();
  const { page, settingsPage: settings, dir } = plinth;
  const before = text(plinth);
  const photo = readFileSync(PHOTO);
  const images = join(dir, "templates", "panel", "images");
  const pane = settings.getByRole("region", { name: "Pages and folders", exact: true });
  const row = pane.getByRole("group", { name: "Background", exact: true });
  const said = settings.locator(".editor__status");
  const isSaved = () => expect(said).toHaveText("Saved. The panel has it now.", TAKEN);
  const undo = settings.getByRole("button", { name: "Undo", exact: true });
  const JPEG = { kind: "image/jpeg", size: "cover" };
  await settings.getByRole("button", { name: "Pages", exact: true }).click();
  await pane.getByRole("treeitem", { name: /^The whole template/ }).click();

  await test.step("chosen, it is seen in the settings and nowhere else", async () => {
    await choosePicture(plinth, PHOTO, () => row.getByRole("button", { name: "Choose an image…", exact: true }).click());
    await expect(row).toContainText("settings.png", TAKEN);
    await expect(pane, "it is over 2048").toContainText(PHOTO_SIZE);
    await expect.poll(() => behindIt(settings, ".editor-panel"), TAKEN).toEqual(JPEG);
    await shot(settings, "editor-background");
    expect(text(plinth), "nothing is written before it is saved").toBe(before);
    expect(existsSync(images), "nor is the picture").toBe(false);
    expect(await behindIt(page, ".panel")).toBeNull();
  });

  await test.step("saved, the whole panel has it", async () => {
    await save(settings).click();
    await isSaved();
    await expect.poll(() => behindIt(page, ".panel"), TAKEN).toEqual(JPEG);
    await expect(page.locator(".panel")).toHaveAttribute("data-panel-background", "");
    await shot(page, "panel-background");
    expect(readdirSync(images)).toEqual([expect.stringMatching(/^settings\.jpe?g$/)]);
    expect(readFileSync(PHOTO).equals(photo), "the one of the user is as it was").toBe(true);
    // Lines of its own, and the others are as they were.
    const [was, is] = [before, text(plinth)].map((yaml) => yaml.split(/\r?\n/));
    const added = is.filter((line) => !was.includes(line)).join("\n");
    expect(added).toMatch(/^panel_background:\s*\{?\s*image: "?images\/settings\.jpe?g"?\s*\}?$/);
    expect(is.filter((line) => was.includes(line))).toEqual(was);
  });

  await test.step("behind the pages, and with one of its own", async () => {
    await row.getByRole("button", { name: "Only behind the pages", exact: true }).click();
    await expect(save(settings)).toBeEnabled(TAKEN);
    await save(settings).click();
    await expect.poll(() => behindIt(page, ".page-slide"), TAKEN).toEqual(JPEG);
    await expect.poll(() => behindIt(page, ".panel"), TAKEN).toBeNull();
    await isSaved();
    // The first page has another one, that moves and fits: it is as it is.
    await pane.getByRole("treeitem").nth(1).click();
    await choosePicture(plinth, BONFIRE, () => row.getByRole("button", { name: /…$/ }).click());
    await expect(row).toContainText("bonfire.webp", TAKEN);
    await expect(save(settings)).toBeEnabled(TAKEN);
    await save(settings).click();
    await expect.poll(() => behindIt(page, ".page-slide"), TAKEN).toEqual({ kind: "image/webp", size: "cover" });
    await isSaved();
    expect(readFileSync(join(images, "bonfire.webp")).equals(readFileSync(BONFIRE))).toBe(true);
    await shot(page, "page-background");
  });

  await test.step("undone, the file is as it was", async () => {
    for (let turn = 0; turn < 3; turn += 1) {
      await expect(undo).toBeEnabled(TAKEN);
      await undo.click();
    }
    await expect(undo).toBeDisabled(TAKEN);
    await expect(save(settings)).toBeEnabled(TAKEN);
    await save(settings).click();
    await expect.poll(() => behindIt(page, ".page-slide"), TAKEN).toBeNull();
    await isSaved();
    expect(text(plinth)).toBe(before);
    expect(readdirSync(images), "what is not used stays").toHaveLength(2);
  });
});

test("a_single_file_is_a_folder_after_saving", async () => {
  const yaml = readFileSync(join(MINE, "template.yaml"), "utf8");
  const applications = (template) => [{ program: "notepad.exe", name: "Notepad", template }];
  let plinth;
  try {
    plinth = await startPlinth({
      template: TEMPLATE,
      files: {
        "templates/alone.yaml": yaml,
        "applications.json": JSON.stringify({ applications: applications("alone.yaml") }),
      },
      prefs: { last_template: "alone.yaml" },
      settings: true,
    });
    const { settingsPage: settings, dir } = plinth;
    const templates = () => readdirSync(join(dir, "templates")).sort();
    const read = (file) => JSON.parse(readFileSync(join(dir, file), "utf8"));
    await toFront(await settingsWindow(plinth.child.pid));
    await settings.getByRole("button", { name: "Buttons", exact: true }).click();
    await settings.waitForSelector(".editor");
    await putPicture(plinth, "Mine", BONFIRE);
    const question = settings.locator(".folder-dialog[open]");

    await test.step("cancelled, nothing is written", async () => {
      await save(settings).click();
      await expect(question).toContainText("alone");
      await shot(settings, "editor-folder");
      await question.getByRole("button", { name: "Cancel", exact: true }).click();
      await expect(question).toHaveCount(0);
      await expect(settings.locator(".editor__status")).toHaveText("There are unsaved changes.");
      expect(templates()).toEqual(["alone.yaml", "panel"]);
      expect(readFileSync(join(dir, "templates", "alone.yaml"), "utf8")).toBe(yaml);
    });

    await test.step("accepted, the file is a folder with the picture", async () => {
      await save(settings).click();
      await question.getByRole("button", { name: "Save", exact: true }).click();
      await expect(question).toHaveCount(0);
      await expect(settings.locator(".editor__status")).toContainText("Saved", TAKEN);
      expect(templates()).toEqual(["alone", "panel"]);
      expect(readdirSync(join(dir, "templates", "alone")).sort()).toEqual(["images", "template.yaml"]);
      const kept = readFileSync(join(dir, "templates", "alone", "images", "bonfire.webp"));
      expect(kept.equals(readFileSync(BONFIRE)), "one that fits is kept as it is").toBe(true);
      await expect.poll(() => filling(plinth.page, "Mine"), TAKEN).not.toBeNull();
      expect(read("applications.json").applications).toEqual(applications("alone/"));
      expect(read("prefs.json").last_template).toBe("alone/");
      const inTray = async () => (await plinth.trayTemplates()).map(({ name }) => name);
      // It said no title: it is given the one it was seen with, and goes on being called so everywhere.
      await expect.poll(inTray, TAKEN).toContain("alone");
      expect(await inTray()).not.toContain("alone/");
      const now = readFileSync(join(dir, "templates", "alone", "template.yaml"), "utf8");
      expect(now).toMatch(/\bname: "alone"/);
    });

    await test.step("and it is the one Plinth opens the next time", async () => {
      plinth = await plinth.restart();
      await expect(plinth.page.getByRole("button", { name: "Mine", exact: true })).toBeVisible();
      await expect.poll(() => filling(plinth.page, "Mine"), TAKEN).not.toBeNull();
    });
  } finally {
    await plinth?.stop();
  }
});

test("a draft with a new picture is checked in time, in a template with large ones", async ({ editor }) => {
  const plinth = await editor(NIEBLA);
  const { settingsPage: settings } = plinth;
  // Asked as the page does: what is timed is Rust.
  const { id } = await choosePicture(plinth, PHOTO, () =>
    settings.evaluate(() => window.__TAURI_INTERNALS__.invoke("pick_picture", { use: "image" })),
  );
  const times = await settings.evaluate(async (id) => {
    const { invoke } = window.__TAURI_INTERNALS__;
    const { key, revision, template } = await invoke("open_editor");
    template.buttons[0].look.image = { kind: "new", id };
    const all = [];
    for (let turn = 0; turn < 5; turn += 1) {
      const from = performance.now();
      const problem = await invoke("check_edit", { key, revision, base: revision, draft: template });
      if (problem !== null) throw new Error(problem.message);
      all.push(Math.round(performance.now() - from));
    }
    return all;
  }, id);
  console.log(`check_edit with niebla and a new picture: ${times.join(", ")} ms`);
  expect(Math.min(...times)).toBeLessThan(150);
});

const MINE = fileURLToPath(new URL("./mine", import.meta.url));

/** `yaml` without the title of its template, alone or by language: a copy has its own. */
const untitled = (yaml) => yaml.replace(/^  name:.*\r?\n(?: {4,}\S.*\r?\n)*/m, "");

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
      await expect(settings.locator(".editor__status")).toContainText("Saving makes V Rising 2");
      await shot(settings, "editor-copy");
      await save(settings).click();
      await expect(settings.locator(".editor__status")).toHaveText(
        /^Saved in V Rising 2\. The panel has it now\.$/,
        TAKEN,
      );
      expect(readdirSync(join(dir, "templates")).sort()).toEqual(["V Rising 2", "mine"]);
      const copy = readFileSync(join(dir, "templates", "V Rising 2", "template.yaml"), "utf8");
      expect(copy).toContain('  name: "V Rising 2"');
      expect(untitled(copy)).toBe(untitled(original).replace('keys: "m"', 'keys: "h"'));
      expect(readFileSync(bundled, "utf8"), "the one of Plinth").toBe(original);
      expect(saved()).toEqual(applications("V Rising 2/"));
      expect(chosen(), "what the user chose").toBe("mine/");
      const inTray = async () =>
        (await plinth.trayTemplates()).map(({ name }) => name).filter((name) => name.startsWith("V Rising"));
      await expect
        .poll(inTray, { ...TAKEN, message: "the tray has the one of Plinth and the copy" })
        .toEqual(["V Rising", "V Rising 2"]);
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
      expect(saved()).toEqual(applications("V Rising 2/"));
    });
  } finally {
    await plinth?.stop();
    for (const pid of programs) await kill(pid);
  }
});

test("a_blank_one_is_on_the_panel", async ({ editor }) => {
  const plinth = await editor();
  const { page, dir, settingsPage: settings } = plinth;
  const before = text(plinth);
  await expect(page.getByRole("button", { name: "Key", exact: true })).toBeVisible();

  await settings
    .getByRole("navigation", { name: "Sections", exact: true })
    .getByRole("button", { name: "Templates", exact: true })
    .click();
  const library = settings.getByRole("region", { name: "Templates", exact: true });
  await library.getByRole("button", { name: "New template", exact: true }).click();
  const dialog = settings.getByRole("dialog", { name: "New template", exact: true });
  await dialog.getByRole("textbox", { name: /^Title\b/ }).fill("Late Shift");
  await shot(settings, "library-new");
  // It is the button of the dialog, which goes with it.
  await dialog.getByRole("button", { name: "Create", exact: true }).click();
  await expect(dialog).toHaveCount(0, TAKEN);

  // The panel has the time and its four buttons, and nothing of the one before.
  await expect(page.getByRole("button", { name: "Key", exact: true })).toHaveCount(0, TAKEN);
  await expect(page.locator("[data-readout]")).toHaveText(/^\d{1,2}:\d{2}/, TAKEN);
  for (const name of ["Back", "Lock", "Mouse", "Quit"]) {
    await expect(page.getByRole("button", { name, exact: true }), name).toBeVisible();
  }
  await shot(page, "blank");

  // It is open in the buttons, and it can be changed.
  await expect(settings.getByRole("combobox", { name: "Template", exact: true })).toHaveValue("Late Shift/");
  const small = settings.locator(".editor-panel");
  await expect(small.getByRole("button", { name: "Mouse", exact: true })).toBeVisible(TAKEN);
  await expect(small.getByRole("button", { name: "Key", exact: true })).toHaveCount(0);
  await expect(settings.getByRole("alert")).toHaveCount(0);

  // It is the one Plinth starts with, and the other is as it was.
  expect(readdirSync(join(dir, "templates")).sort()).toEqual(["Late Shift", "panel"]);
  expect(readFileSync(join(dir, "templates", "Late Shift", "template.yaml"), "utf8")).toContain('name: "Late Shift"');
  expect(JSON.parse(readFileSync(join(dir, "prefs.json"), "utf8")).last_template).toBe("Late Shift/");
  expect(text(plinth)).toBe(before);
});

/** Goes to the section `name` of the settings, by its menu. */
const goTo = (settings, name) =>
  settings.getByRole("navigation", { name: "Sections", exact: true }).getByRole("button", { name, exact: true }).click();

/** All that is done with a template, one thing after the other, from there being none to there being none. */
test("from_nothing_to_a_template_with_a_folder", async ({ editor }) => {
  const plinth = await editor();
  const { page, dir, settingsPage: settings } = plinth;
  const other = text(plinth);
  const folder = join(dir, "templates", "Late Shift");
  const yaml = () => readFileSync(join(folder, "template.yaml"), "utf8");
  const said = settings.locator(".editor__status");
  const small = settings.locator(".editor-panel");
  const pane = settings.getByRole("region", { name: "Pages and folders", exact: true });
  const inPane = (role, name) => pane.getByRole(role, { name, exact: true });
  const onPanel = (name) => page.getByRole("button", { name, exact: true });
  const library = settings.getByRole("region", { name: "Templates", exact: true });
  const picked = settings.getByRole("combobox", { name: "Template", exact: true });

  await test.step("it is made, blank", async () => {
    await goTo(settings, "Templates");
    await library.getByRole("button", { name: "New template", exact: true }).click();
    const dialog = settings.getByRole("dialog", { name: "New template", exact: true });
    await dialog.getByRole("textbox", { name: /^Title\b/ }).fill("Late Shift");
    await dialog.getByRole("button", { name: "Create", exact: true }).click();
    await expect(picked).toHaveValue("Late Shift/", TAKEN);
    await expect(small.getByRole("button", { name: "Mouse", exact: true })).toBeVisible(TAKEN);
  });
  const blank = yaml();

  await test.step("a page, a folder and a theme", async () => {
    await settings.getByRole("button", { name: "Pages", exact: true }).click();
    await inPane("button", "Add a page").click();
    await inPane("textbox", "Name of the page").fill("Fishing");
    // The button that opens the folder is the one of the page in sight, which is no longer empty with it.
    await inPane("button", "Add a folder").click();
    await inPane("textbox", "Name of the folder").fill("Spells");
    await expect(small.getByRole("button", { name: "Back", exact: true }).first()).toBeVisible();
    await pane.getByRole("treeitem", { name: /^The whole template/ }).click();
    await inPane("radio", "Neon").click();
    await expect(inPane("radio", "Neon")).toBeChecked();
    await shot(settings, "whole-draft");
    expect(yaml(), "nothing is written before it is saved").toBe(blank);
    await expect(save(settings)).toBeEnabled(TAKEN);
    await save(settings).click();
    await expect(said).toHaveText("Saved. The panel has it now.", TAKEN);
  });
  const whole = yaml();
  for (const has of ['name: "Late Shift"', 'name: "Fishing"', 'name: "Spells"', "app.open_folder:folder_1", "neon"]) expect(whole).toContain(has);

  await test.step("the panel has all of it", async () => {
    // It is asked as its page does, and told to read again what it draws: the settings go over it.
    const ask = (cmd, args) => page.evaluate(([cmd, args]) => window.__TAURI_INTERNALS__.invoke(cmd, args), [cmd, args]);
    await ask("navigate", { intent: { kind: "nextPage" } });
    await ask("plugin:event|emit", { event: "panel-changed", payload: null });
    await expect(onPanel("Spells")).toBeVisible(TAKEN);
    await expect.poll(() => behind(onPanel("Spells")).catch(() => null), TAKEN).toBe("rgba(5, 6, 10, 0.85)");
    await ask("navigate", { intent: { kind: "openFolder", folder: "folder_1" } });
    await ask("plugin:event|emit", { event: "panel-changed", payload: null });
    await expect(onPanel("Spells")).toHaveCount(0, TAKEN);
    await shot(page, "whole-folder");
  });

  const row = (name) => library.getByRole("listitem").filter({ has: settings.getByText(name, { exact: true }) });
  await test.step("it is called in another way", async () => {
    await goTo(settings, "Templates");
    await row("Late Shift").getByRole("button", { name: "Rename Late Shift", exact: true }).click();
    await library.getByRole("textbox", { name: /^Title\b/ }).fill("Day Shift");
    await settings.keyboard.press("Enter");
    await expect(row("Day Shift")).toContainText("On the panel", TAKEN);
    await expect(picked).toHaveValue("Late Shift/");
    expect(yaml()).toBe(whole.replace('name: "Late Shift"', 'name: "Day Shift"'));
    const inTray = async () => (await plinth.trayTemplates()).map(({ name }) => name);
    await expect.poll(inTray, TAKEN).toContain("Day Shift");
  });

  await test.step("and it goes to the bin", async () => {
    const last = yaml();
    await row("Day Shift").getByRole("button", { name: "Delete Day Shift", exact: true }).click();
    const dialog = settings.getByRole("dialog", { name: /^Delete\b.*\bDay Shift\b/ });
    await dialog.getByRole("button", { name: /^Delete\b/ }).click();
    await expect(dialog).toHaveCount(0, { timeout: 15_000 });
    await expect(row("Day Shift")).toHaveCount(0, TAKEN);
    await expect(settings.getByRole("alert")).toHaveCount(0);
    await expect(picked).toHaveValue("builtin:desktop/", TAKEN);
    await expect(onPanel("Spells")).toHaveCount(0, TAKEN);
    expect(readdirSync(join(dir, "templates"))).toEqual(["panel"]);
    expect(text(plinth), "the other one is as it was").toBe(other);
    // Taken back, so that nothing of this is left in the bin.
    await undelete(folder);
    expect(yaml()).toBe(last);
  });
});

/** The Recycle Bin is the one of Windows: what is there is taken back whole, and no other of it is touched. */
test("one_restored_is_listed_again", async ({ editor }) => {
  const plinth = await editor();
  const { page, dir, child, settingsPage: settings } = plinth;
  const templates = join(dir, "templates");
  const folder = join(templates, "panel");
  const files = () => Object.fromEntries(readdirSync(folder).sort().map((name) => [name, readFileSync(join(folder, name))]));
  const before = files();
  expect(Object.keys(before), "it has a picture").toEqual(["moving.svg", "template.yaml"]);
  const chosen = () => JSON.parse(readFileSync(join(dir, "prefs.json"), "utf8")).last_template;
  const key = page.getByRole("button", { name: "Key", exact: true });
  await expect(key).toBeVisible();

  await settings
    .getByRole("navigation", { name: "Sections", exact: true })
    .getByRole("button", { name: "Templates", exact: true })
    .click();
  const library = settings.getByRole("region", { name: "Templates", exact: true });
  const row = library.getByRole("listitem").filter({ has: settings.getByText(`${basename(folder)}/`, { exact: true }) });
  await expect(row).toContainText("On the panel");
  await row.getByRole("button", { name: /^Delete\b/ }).click();
  const dialog = settings.getByRole("dialog", { name: /^Delete\b.*\bpanel\b/ });
  await shot(settings, "library-delete");
  await dialog.getByRole("button", { name: /^Delete\b/ }).click();

  // It is not asked again: it went to the bin, and the panel to `Night Shift`.
  await expect(dialog).toHaveCount(0, { timeout: 15_000 });
  await expect(settings.getByRole("alert")).toHaveCount(0);
  await expect(row).toHaveCount(0);
  await expect(key).toHaveCount(0, TAKEN);
  await expect(settings.getByRole("combobox", { name: "Template", exact: true })).toHaveValue("builtin:desktop/");
  expect(existsSync(folder)).toBe(false);
  expect(readdirSync(templates), "nor is anything of it left").toEqual([]);
  expect(chosen()).not.toBe("panel/");

  await undelete(folder);
  expect(files()).toEqual(before);
  // Nobody tells Plinth: it looks again when its window has the focus back.
  const notepad = await openNotepad();
  try {
    await toFront(await settingsWindow(child.pid));
    await expect(row).toBeVisible(TAKEN);
    await expect(row).not.toContainText("On the panel");
    await shot(settings, "library-restored");
    // It can be put on the panel, as any other.
    await row.getByRole("button", { name: /^Put\b.*\bon the panel\b/ }).click();
    await expect(key).toBeVisible(TAKEN);
  } finally {
    await kill(notepad.pid);
  }
});

// Windows may ask while the settings are closed, and opened again: whoever asked for it does not hear what came of it.
for (const [what, isClosed, isOpenAgain] of [
  ["with the settings open, there", false, false],
  ["with the settings closed, on the panel", true, false],
  ["with the settings closed and open again, on the panel", true, true],
]) {
  test(`what_fails_of_deleting_is_told ${what}`, async () => {
    const applications = [{ program: "notepad.exe", name: "Notepad", template: "panel/" }];
    const plinth = await startPlinth({ template: TEMPLATE, files: { "applications.json": JSON.stringify({ applications }), "hold-the-bin": "" }, settings: true });
    const { page, dir, child, settingsPage: settings } = plinth;
    const folder = join(dir, "templates", "panel");
    try {
      // The list of the applications cannot be written: what it is written in first is a folder.
      mkdirSync(join(dir, "applications.json.new"));
      await goTo(settings, "Templates");
      const library = settings.getByRole("region", { name: "Templates", exact: true });
      await library.getByRole("button", { name: /^Delete panel\b/ }).click();
      await settings.getByRole("dialog", { name: /^Delete\b.*\bpanel\b/ }).getByRole("button", { name: /^Delete\b/ }).click();
      await expect.poll(() => existsSync(join(dir, "bin-held")), TAKEN).toBe(true);
      if (isClosed) await closeWindow(await settingsWindow(child.pid));
      if (isOpenAgain) {
        plinth.pickInTray("settings");
        await expect.poll(() => settingsWindow(child.pid).then((hwnd) => Number(hwnd) > 0, () => false), { timeout: 15_000 }).toBe(true);
      }
      expect(existsSync(folder), "nothing is deleted yet").toBe(true);
      rmSync(join(dir, "hold-the-bin"));

      const onPanel = page.getByRole("alert").filter({ hasText: "applications.json" });
      if (isClosed) {
        await expect(onPanel).toContainText("Notepad", { timeout: 15_000 });
        await expect(onPanel).toContainText("Delete panel");
        await expect(onPanel).not.toContainText("did not load");
      } else {
        await expect(settings.getByRole("alert")).toContainText("Notepad", { timeout: 15_000 });
        await expect(onPanel).toHaveCount(0);
      }
      expect(existsSync(folder)).toBe(false);
      // Taken back, so that nothing of this is left in the bin.
      await undelete(folder);
    } finally {
      await plinth.stop();
    }
  });
}

// The panel is not there to say it: the settings that were closed open again, as for what fails in the tray.
test("what_fails_of_deleting_is_told with the panel off and the settings closed, in the settings", async () => {
  const applications = [{ program: "notepad.exe", name: "Notepad", template: "panel/" }];
  const plinth = await startPlinth({ template: TEMPLATE, files: { "applications.json": JSON.stringify({ applications }), "hold-the-bin": "" }, settings: true });
  const { page, dir, child, settingsPage: settings } = plinth;
  const folder = join(dir, "templates", "panel");
  try {
    await settings.getByRole("checkbox", { name: "Show the panel on this PC", exact: true }).click();
    await expect.poll(() => panelIsVisible(child.pid), TAKEN).toBe(false);
    mkdirSync(join(dir, "applications.json.new"));
    await goTo(settings, "Templates");
    const library = settings.getByRole("region", { name: "Templates", exact: true });
    await library.getByRole("button", { name: /^Delete panel\b/ }).click();
    await settings.getByRole("dialog", { name: /^Delete\b.*\bpanel\b/ }).getByRole("button", { name: /^Delete\b/ }).click();
    await expect.poll(() => existsSync(join(dir, "bin-held")), TAKEN).toBe(true);
    await closeWindow(await settingsWindow(child.pid));
    rmSync(join(dir, "hold-the-bin"));

    const context = page.context();
    const now = () => context.pages().find((one) => !one.isClosed() && one.url().endsWith("#settings"));
    await expect.poll(() => now() !== undefined, { timeout: 15_000 }).toBe(true);
    const said = now().getByRole("alert");
    await expect(said).toContainText("Notepad", { timeout: 15_000 });
    await expect(said).toContainText("Delete panel");
    await expect(said).not.toContainText("did not load");
    expect(await panelIsVisible(child.pid), "the panel stays off").toBe(false);
    await expect(page.getByRole("alert"), "nor does it wait for it").toHaveCount(0);
    expect(existsSync(folder)).toBe(false);
    await undelete(folder);
  } finally {
    await plinth.stop();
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
    await page.waitForTimeout(400);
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
    await expect.poll(checked, TAKEN).toEqual(["V Rising"]);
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
      /^You are changing mine\/?\. The panel shows V Rising\.$/,
      TAKEN,
    );
    await expect(question(settings, "mine"), "nobody chose it").toHaveCount(0);
    await expect(key(settings)).toHaveText("H");

    // The settings in front leave Notepad as the application in use.
    await toFront(hwnd);
    await save(settings).click();
    await expect(settings.locator(".editor__status")).toHaveText(
      /^Saved mine\/?\. The panel shows it when its turn comes\.$/,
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
const [ENYE, ORDINAL, CEDILLA, ISO, GRAVE, ACUTE, E, N, SHIFT, ALTGR] = [
  0x27, 0x29, 0x2b, 0x56, 0x1a, 0x28, 0x12, 0x31, 0x2a, 0x138,
];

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
      const note = settings.getByText("Plinth does not combine AltGr with another key. Ctrl + Alt + E types “€” too.", { exact: true });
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

for (const { name, keys, sign, use } of [
  { name: "a letter", keys: [ALTGR, N], sign: "ñ", use: "Ctrl + Alt + N" },
  { name: "its capital", keys: [ALTGR, SHIFT, N], sign: "Ñ", use: "Ctrl + Shift + Alt + N" },
]) {
  test(`what_altgr_types_is_typed_with_ctrl_and_alt: ${name}`, async ({ editor }) => {
    const international = await internationalKeyboard();
    try {
      const plinth = await editor();
      const { child, page, settingsPage: settings } = plinth;
      const hwnd = await settingsWindow(child.pid);
      await international.on(hwnd);
      await change(settings, "Key", ...keys);
      await expect(
        settings.getByText(`Plinth does not combine AltGr with another key. ${use} types “${sign}” too.`, { exact: true }),
      ).toBeVisible(TAKEN);
      await shot(settings, `editor-altgr-${sign === "ñ" ? "letter" : "capital"}`);
      await settings.getByRole("button", { name: `Use ${use}`, exact: true }).click();
      await save(settings).click();
      await expect(settings.locator(".editor__status")).toHaveText("Saved. The panel has it now.", TAKEN);

      // The settings go over the panel: it could not be pressed.
      await closeWindow(hwnd);
      const notepad = await openNotepad();
      try {
        await international.on(notepad.hwnd);
        const { x, y } = await centerOf(page, "Key");
        await click(x, y);
        await expect.poll(() => notepadText(notepad.hwnd), TAKEN).toBe(sign);
      } finally {
        await kill(notepad.pid);
      }
    } finally {
      await international.takeAway();
    }
  });
}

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

test("buttons_taken_away_and_saved_come_back_as_they_were", async ({ editor }) => {
  const plinth = await editor();
  const { page, settingsPage: settings } = plinth;
  const before = text(plinth);
  const small = settings.locator(".editor-panel");
  const inSettings = (name) => small.getByRole("button", { name, exact: true });
  const said = settings.locator(".editor__status");
  const saveIt = async () => {
    await save(settings).click();
    await expect(said).toHaveText("Saved. The panel has it now.", TAKEN);
  };
  // One with a picture of its own and one with its name in two languages.
  for (const name of ["Moving", "Key"]) {
    await inSettings(name).click();
    await settings.getByRole("button", { name: "Remove the button", exact: true }).click();
    await expect(inSettings(name)).toHaveCount(0);
    await saveIt();
  }
  expect(text(plinth)).not.toMatch(/moving|Tecla/);
  await expect(page.getByRole("button", { name: "Moving", exact: true })).toHaveCount(0);

  const undo = settings.getByRole("button", { name: "Undo", exact: true });
  await undo.click();
  await expect(inSettings("Key")).toBeVisible();
  await undo.click();
  await expect(inSettings("Moving")).toBeVisible();
  // Its picture is no icon: the small panel has it behind the button, as the panel does.
  await expect(inSettings("Moving").locator(".editor-panel__image"), "with its picture").toHaveCount(1);
  await saveIt();
  expect(text(plinth), "the file is as it was").toBe(before);
  await expect(page.getByRole("button", { name: "Moving", exact: true })).toBeVisible();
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

test("a_large_button_is_large_on_the_panel", async ({ editor }) => {
  const plinth = await editor();
  const { page, settingsPage: settings } = plinth;
  const before = text(plinth);
  const said = settings.locator(".editor__status");
  const boxOf = (name) => page.getByRole("button", { name, exact: true }).boundingBox();
  const small = await boxOf("Chord");
  // Saving draws the page anew: between the old one and the new one there is no box to measure.
  const widthNow = async () => (await boxOf("Chord"))?.width ?? 0;

  // It has a gap on its right, and Hold below.
  await settings.locator(".editor-panel").getByRole("button", { name: "Chord", exact: true }).click();
  await settings.getByRole("tab", { name: /^Look/ }).click();
  const size = settings.getByRole("tabpanel").getByRole("group", { name: "Size", exact: true });
  await size.getByRole("button", { name: "One column more", exact: true }).click();
  await expect(size).toHaveText(/Height\D*1\D.*Width\D*2/s);
  await shot(settings, "editor-size");
  expect(text(plinth), "nothing is written before it is saved").toBe(before);
  await save(settings).click();
  await expect(said).toHaveText("Saved. The panel has it now.", TAKEN);

  // Two cells and what there is between them, from the same place and as high.
  await expect.poll(async () => (await widthNow()) / small.width, TAKEN).toBeGreaterThanOrEqual(2);
  const large = await boxOf("Chord");
  expect(large.width / small.width).toBeLessThan(2.5);
  for (const side of ["x", "y", "height"]) expect(Math.abs(large[side] - small[side]), side).toBeLessThan(1.5);
  // Only its line has changed.
  const [was, is] = [before.split("\n"), text(plinth).split("\n")];
  expect(is.filter((line) => !was.includes(line))).toEqual([expect.stringMatching(/id: chord,.*col_span: 2\b/)]);
  expect(is).toHaveLength(was.length);

  await settings.getByRole("button", { name: "Undo", exact: true }).click();
  await save(settings).click();
  await expect.poll(async () => Math.abs((await widthNow()) - small.width), TAKEN).toBeLessThan(1.5);
  expect(text(plinth), "the file is as it was").toBe(before);
});

test("a_copy_is_on_the_panel", async ({ editor }) => {
  const plinth = await editor();
  const { page, settingsPage: settings } = plinth;
  const before = text(plinth);
  const small = settings.locator(".editor-panel");
  const said = settings.locator(".editor__status");
  const onPanel = (name) => page.getByRole("button", { name, exact: true });

  // One with a picture of its own.
  await small.getByRole("button", { name: "Moving", exact: true }).click();
  await settings.locator(".editor-card__top").getByRole("button", { name: "Duplicate", exact: true }).click();
  await expect(small.locator('[data-button="button_1"]')).toHaveAttribute("aria-pressed", "true");
  await settings.getByRole("textbox", { name: "Name", exact: true }).fill("Twin");
  await shot(settings, "editor-copy");
  expect(text(plinth), "nothing is written before it is saved").toBe(before);
  await save(settings).click();
  await expect(said).toHaveText("Saved. The panel has it now.", TAKEN);
  await expect(onPanel("Moving")).toBeVisible();
  await expect(onPanel("Twin")).toBeVisible();
  await expect(onPanel("Twin").locator(".plinth-button__image"), "with its picture").toHaveCount(1);
  // A line more, and the rest as it was.
  const was = before.split("\n");
  const more = text(plinth).split("\n").filter((line) => !was.includes(line));
  expect(more).toEqual([expect.stringMatching(/button_1.*moving\.svg/)]);
  expect(text(plinth).replace(`${more[0]}\n`, "")).toBe(before);

  // Without the first one it is still there.
  await small.getByRole("button", { name: "Moving", exact: true }).click();
  await settings.getByRole("button", { name: "Remove the button", exact: true }).click();
  await expect(small.getByRole("button", { name: "Moving", exact: true })).toHaveCount(0);
  await save(settings).click();
  await expect(onPanel("Moving")).toHaveCount(0);
  await expect(onPanel("Twin").locator(".plinth-button__image")).toHaveCount(1);

  // The settings go over the panel: it could not be pressed.
  await closeWindow(await settingsWindow(plinth.child.pid));
  const notepad = await openNotepad();
  try {
    const { x, y } = await centerOf(page, "Twin");
    await click(x, y);
    await expect.poll(() => notepadText(notepad.hwnd), TAKEN).toBe("v");
  } finally {
    await kill(notepad.pid);
  }
});

/** The load of the processor as a text, with a gap beside it. */
const A_TEXT = `schema_version: "1.0"
metadata: { game: "Desktop", version: "meters", author: "plinth" }
grid: { rows: 1, cols: 2 }
pages:
  - id: main
    components:
      # By hand.
      - { id: cpu, position: { row: 0, col: 0 }, keys: "m", label: "CPU {value}%", show: { source: system.cpu } }   # the load
sidebar: { default_side: right, components: [] }
`;

test("a_text_is_a_radar_on_the_panel_after_saving", async ({ editor }) => {
  const folder = mkdtempSync(join(DATA_ROOT, "meters-"));
  const template = join(folder, "meters");
  mkdirSync(template);
  writeFileSync(join(template, "template.yaml"), A_TEXT);
  try {
    const plinth = await editor(template);
    const { page, settingsPage: settings } = plinth;
    const file = () => readFileSync(join(plinth.dir, "templates", "meters", "template.yaml"), "utf8");
    const small = settings.locator(".editor-panel");
    const said = settings.locator(".editor__status");
    /** The keys of the panel with a radar that says a number, and as many dots as its tens: no reading is waited for by a time of its own. */
    const radars = async () => {
      // Those there are now: one that goes meanwhile would be waited for, by its place, until the end.
      const keys = await page.locator(".plinth-button").elementHandles();
      const seen = await Promise.all(keys.map(async (key) => ({ text: await key.innerText(), dots: await key.evaluate(dotsIn) })));
      return seen.filter(({ text, dots }) => dots !== null && /\d\s?%/.test(text)).length;
    };
    const READ = { timeout: 30_000 };

    await small.locator('[data-button="cpu"]').click();
    await settings.locator(".to-widget button").click();
    await expect(settings.locator(".widget-panel")).toBeVisible();
    await expect.poll(() => small.locator('[data-button="cpu"]').evaluate(dotsIn), "its drawing in small").not.toBeNull();
    expect(file(), "nothing is written before it is saved").toBe(A_TEXT);
    expect(await radars()).toBe(0);
    await shot(settings, "editor-widget");
    await save(settings).click();
    await expect(said).toHaveText("Saved. The panel has it now.", TAKEN);
    await expect.poll(radars, READ).toBe(1);
    await shot(page, "editor-widget-panel");
    // Only its line is another one, with what it did and what was beside it.
    const [was, is] = [A_TEXT.split("\n"), file().split("\n")];
    expect(is.filter((line) => !was.includes(line))).toEqual([expect.stringMatching(/id: cpu,.*keys: "m",.*CPU.*performance-meter.*# the load/)]);
    expect(is).toHaveLength(was.length);

    // One more, in the gap.
    await settings.locator(".editor__add-widget").click();
    await save(settings).click();
    await expect.poll(radars, READ).toBe(2);

    for (let n = 0; n < 2; n += 1) await settings.getByRole("button", { name: "Undo", exact: true }).click();
    await save(settings).click();
    await expect(said, "what came of undoing both").toHaveText("Saved. The panel has it now.", TAKEN);
    await expect.poll(radars, READ).toBe(0);
    expect(file(), "the file is as it was").toBe(A_TEXT);
  } finally {
    rmSync(folder, { recursive: true, force: true, maxRetries: 20, retryDelay: 250 });
  }
});

/** A radar by hand, in a template that changes nothing of it yet. */
const A_RADAR = A_TEXT.replace('label: "CPU {value}%", show: { source: system.cpu }', 'label: "CPU", widget: { name: performance-meter }');

test("a_colour_of_the_radar_is_on_the_panel_after_saving", async ({ editor }) => {
  const folder = mkdtempSync(join(DATA_ROOT, "colours-"));
  const template = join(folder, "meters");
  mkdirSync(template);
  writeFileSync(join(template, "template.yaml"), A_RADAR);
  try {
    const plinth = await editor(template);
    const { page, settingsPage: settings } = plinth;
    const mine = join(plinth.dir, "templates", "meters");
    const text = () => readFileSync(join(mine, "template.yaml"), "utf8");
    const colours = join(mine, "widgets", "performance-meter", "widget.yaml");
    const signal = settings.locator('.widget-parts [data-part="signal"]');
    /** The colour each radar of `where` is told to paint its signal with. */
    const signals = (where) =>
      where.locator("body").evaluate((body) =>
        [...body.querySelectorAll("*")].filter((one) => one.shadowRoot !== null).map((one) => one.style.getPropertyValue("--w-signal").trim().toLowerCase()),
      );
    const saveIt = async () => {
      await save(settings).click();
      await expect(settings.locator(".editor__status")).toHaveText("Saved. The panel has it now.", TAKEN);
    };

    await settings.locator('.editor-panel [data-button="cpu"]').click();
    await signal.locator(".widget-parts__colour").click();
    await settings.locator(".colour-field[open] .colour-field__code").fill("#ffcc00");
    await settings.keyboard.press("Escape");
    await expect.poll(() => signals(settings), "in small, before it is saved").toContain("#ffcc00");
    expect(existsSync(colours), "nothing is written before it is saved").toBe(false);
    await shot(settings, "editor-widget-colours");
    await saveIt();
    await expect.poll(() => signals(page), TAKEN).toEqual(["#ffcc00"]);
    await shot(page, "editor-widget-colours-panel");
    expect(text(), "the template is as it was").toBe(A_RADAR);
    expect(readFileSync(colours, "utf8")).toContain("#ffcc00");

    // The file goes with the only thing it said, and its folders with it.
    await settings.getByRole("button", { name: "Undo", exact: true }).click();
    await saveIt();
    await expect.poll(() => signals(page), TAKEN).not.toEqual(["#ffcc00"]);
    expect(existsSync(join(mine, "widgets"))).toBe(false);
    expect(text()).toBe(A_RADAR);
  } finally {
    rmSync(folder, { recursive: true, force: true, maxRetries: 20, retryDelay: 250 });
  }
});

test("the_panel_has_the_new_page_after_saving", async ({ editor }) => {
  const plinth = await editor();
  const { page, settingsPage: settings } = plinth;
  const before = text(plinth);
  const small = settings.locator(".editor-panel");
  const said = settings.locator(".editor__status");
  const button = (name) => settings.getByRole("button", { name, exact: true });
  const pane = settings.getByRole("region", { name: "Pages and folders", exact: true });
  const saveIt = async () => {
    await save(settings).click();
    await expect(said).toHaveText("Saved. The panel has it now.", TAKEN);
  };
  // The settings go over the panel, so it is asked as its page does.
  const ask = (cmd, args) => page.evaluate(([cmd, args]) => window.__TAURI_INTERNALS__.invoke(cmd, args), [cmd, args]);
  const viewKey = async () => (await ask("render_state")).view.key;

  await button("Pages").click();
  await pane.getByRole("button", { name: "Add a page", exact: true }).click();
  await pane.getByRole("textbox", { name: "Name of the page", exact: true }).fill("Fishing");
  await expect(save(settings), "it has no buttons").toBeDisabled(TAKEN);
  await small.locator(".editor-panel__page").getByRole("button", { name: "Add a button here", exact: true }).first().click();
  await settings.getByRole("textbox", { name: "Name", exact: true }).fill("Rod");
  await settings
    .getByRole("group", { name: "What it does", exact: true })
    .getByRole("button", { name: "Key", exact: true })
    .click();
  // It may be waiting already: pressed again, it would stop.
  if ((await key(settings).textContent()) !== "Press the key…") await key(settings).click();
  await expect(key(settings)).toHaveText("Press the key…");
  await chord(X);
  await expect(key(settings)).toHaveText("X", TAKEN);
  await shot(settings, "editor-new-page");
  expect(text(plinth), "nothing is written before it is saved").toBe(before);
  await saveIt();

  // What there was is as it was, and the page is some lines more, all together after those of the root.
  const after = text(plinth);
  const start = after.indexOf("  - id: \"page_1\"");
  const end = after.indexOf("folders:");
  expect(start).toBeGreaterThan(after.indexOf("id: other"));
  expect(after.slice(0, start) + after.slice(end)).toBe(before);
  expect(after.slice(start, end)).toMatch(/name: "Fishing"\r?\n +grid: \{ rows: 2, cols: 5 \}\r?\n +components:\r?\n +- \{ id: "button_1".*\r?\n$/);
  await ask("navigate", { intent: { kind: "goToPage", page: "page_1" } });
  expect(await viewKey()).toBe("root/page_1");
  // It is answered to whoever asks, which here is not what draws the panel: it is told to read it again.
  await ask("plugin:event|emit", { event: "panel-changed", payload: null });
  await expect(page.getByRole("button", { name: "Rod", exact: true })).toBeVisible(TAKEN);

  // It goes while the panel is on it, which goes back to the first one; and undone it is there again.
  await button("Pages").click();
  await pane.getByRole("treeitem", { name: /^Fishing/ }).click();
  await pane.getByRole("button", { name: "Delete the page", exact: true }).click();
  await settings
    .getByRole("dialog", { name: /^Delete the page .*Fishing/ })
    .getByRole("button", { name: "Delete", exact: true })
    .click();
  await expect(pane.getByRole("treeitem", { name: /^Fishing/ })).toHaveCount(0, TAKEN);
  await saveIt();
  expect(text(plinth)).toBe(before);
  expect(await viewKey()).toBe("root/first");
  await expect(page.getByRole("button", { name: "Key", exact: true })).toBeVisible();
  await button("Undo").click();
  await saveIt();
  expect(text(plinth)).toBe(after);
});

test("the_new_folder_opens_goes_back_and_closes_after_a_key", async ({ editor }) => {
  const plinth = await editor();
  const { page, settingsPage: settings } = plinth;
  const before = text(plinth);
  const small = settings.locator(".editor-panel");
  const said = settings.locator(".editor__status");
  const button = (name) => settings.getByRole("button", { name, exact: true });
  const pane = settings.getByRole("region", { name: "Pages and folders", exact: true });
  const onPanel = (name) => page.getByRole("button", { name, exact: true });
  const saveIt = async () => {
    await save(settings).click();
    await expect(said).toHaveText("Saved. The panel has it now.", TAKEN);
  };

  await button("Pages").click();
  await pane.getByRole("button", { name: "Add a folder", exact: true }).click();
  await expect(said, "it has no name").toHaveText("The folder needs a name.", TAKEN);
  await pane.getByRole("textbox", { name: "Name of the folder", exact: true }).fill("Spells");
  await shot(settings, "editor-new-folder");
  // Its page is the one in sight.
  await expect(small.getByRole("button", { name: "Back", exact: true })).toBeVisible();
  await small.locator(".editor-panel__page").getByRole("button", { name: "Add a button here", exact: true }).first().click();
  await settings.getByRole("textbox", { name: "Name", exact: true }).fill("Cast");
  await settings
    .getByRole("group", { name: "What it does", exact: true })
    .getByRole("button", { name: "Key", exact: true })
    .click();
  // It may be waiting already: pressed again, it would stop.
  if ((await key(settings).textContent()) !== "Press the key…") await key(settings).click();
  await expect(key(settings)).toHaveText("Press the key…");
  await chord(X);
  await expect(key(settings)).toHaveText("X", TAKEN);
  expect(text(plinth), "nothing is written before it is saved").toBe(before);
  await saveIt();

  // What there was is as it was: the folder is some lines more after the others, and what opens it one more on its page.
  const after = text(plinth);
  const start = after.indexOf('  - id: "folder_1"');
  const end = after.indexOf("sidebar:");
  expect(start).toBeGreaterThan(after.indexOf("id: hammer"));
  const folder = after.slice(start, end);
  expect(folder).toContain('name: "Spells"');
  expect(folder, "it closes, which is what one that says nothing does").not.toContain("after_press");
  const rest = (after.slice(0, start) + after.slice(end)).split("\n");
  const opens = rest.filter((line) => line.includes("app.open_folder:folder_1"));
  expect(opens).toHaveLength(1);
  expect(rest.filter((line) => line !== opens[0]).join("\n")).toBe(before);

  // The settings go over the panel: it could not be pressed.
  await closeWindow(await settingsWindow(plinth.child.pid));
  const notepad = await openNotepad();
  try {
    const press = async (name) => {
      await expect(onPanel(name)).toBeVisible(TAKEN);
      // It comes in from one side: until it is still, its place is not where it will be.
      await shot(page, `new-folder-${name.toLowerCase()}`);
      const { x, y } = await centerOf(page, name);
      await click(x, y);
    };
    await press("Spells");
    await press("Back");
    await expect(onPanel("Chord")).toBeVisible(TAKEN);
    await press("Spells");
    await press("Cast");
    await expect.poll(() => notepadText(notepad.hwnd), TAKEN).toBe("x");
    await expect(onPanel("Chord"), "it closed").toBeVisible(TAKEN);
    await expect(onPanel("Cast")).toHaveCount(0, TAKEN);
  } finally {
    await kill(notepad.pid);
  }
});

/** A button of two states, each with keys of its own, that writes only one of them. */
const LAMP = `schema_version: "1.0"
metadata: { game: "Desktop", version: "real-panel", author: "plinth" }
pages:
  - id: first
    components:
      - id: lamp
        position: { row: 0, col: 0 }
        label: "Lamp"
        keys: "k"  # out
        show:
          source: self.toggle
          states:
            - { value: on, label: "Lit", keys: "i" }  # it burns
      - { id: other, position: { row: 0, col: 1 }, keys: "n", label: "Other" }
sidebar:
  default_side: right
  components:
    - { id: lock, position: { row: 0, col: 0 }, action: "app.toggle_lock", label: "Lock" }
`;

/** The states of the button that is chosen, by their names. */
const stateOf = (settings, name) =>
  settings.locator(".editor-card").getByRole("group", { name: "State", exact: true }).getByRole("button", { name: new RegExp(`^${name}$`, "i") });

test("each_state_sends_its_keys", async () => {
  let plinth;
  try {
    plinth = await startPlinth({
      template: TEMPLATE,
      files: { "templates/lamp.yaml": LAMP },
      prefs: { last_template: "lamp.yaml" },
      settings: true,
    });
    const { page, settingsPage: settings, dir } = plinth;
    const written = () => readFileSync(join(dir, "templates", "lamp.yaml"), "utf8");
    await toFront(await settingsWindow(plinth.child.pid));
    await settings.getByRole("button", { name: "Buttons", exact: true }).click();
    await settings.waitForSelector(".editor");
    await settings.locator('.editor-panel [data-button="lamp"]').click();
    for (const [state, code, shown] of [
      ["On", H, "H"],
      ["Off", X, "X"],
    ]) {
      await stateOf(settings, state).click();
      await expect(stateOf(settings, state)).toHaveAttribute("aria-pressed", "true");
      await key(settings).click();
      await expect(key(settings)).toHaveText("Press the key…");
      await chord(code);
      await expect(key(settings)).toHaveText(shown, TAKEN);
    }
    await stateOf(settings, "On").click();
    await expect(key(settings), "the other one keeps its own").toHaveText("H");
    await shot(settings, "editor-states");
    expect(written(), "nothing is written before it is saved").toBe(LAMP);
    await save(settings).click();
    await expect(settings.locator(".editor__status")).toHaveText("Saved. The panel has it now.", TAKEN);
    // Only the two keys: the comments and the rest are as they were.
    expect(written()).toBe(LAMP.replace('"k"', '"x"').replace('"i"', '"h"'));

    // The settings go over the panel: it could not be pressed.
    await closeWindow(await settingsWindow(plinth.child.pid));
    const notepad = await openNotepad();
    try {
      const off = await centerOf(page, "Lamp");
      await click(off.x, off.y);
      await expect.poll(() => notepadText(notepad.hwnd), TAKEN).toBe("x");
      await expect(page.getByRole("button", { name: "Lit", exact: true })).toBeVisible(TAKEN);
      const on = await centerOf(page, "Lit");
      await click(on.x, on.y);
      await expect.poll(() => notepadText(notepad.hwnd), TAKEN).toBe("xh");
      await expect(page.getByRole("button", { name: "Lamp", exact: true })).toBeVisible(TAKEN);
    } finally {
      await kill(notepad.pid);
    }
  } finally {
    await plinth?.stop();
  }
});

/**
 * A macro of sixteen steps of every kind, one on a loop, a button of two states with its name and its
 * keys in two languages, and one with as many limits as there can be, whose value is in its name. Those two, and
 * the one of two limits, have everything hard to read, in their states too.
 */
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
        sublabel: "Of the game"
        icon: "lucide:maximize"
        style: { color.button.text.rest: "#30323c", color.button.border: "#11121a" }
        show:
          source: self.toggle
          states:
            - value: on
              label: { en: "Exit full screen", es: "Salir de pantalla completa" }
              keys: "ctrl+shift+f11"
              tone: warning
            - value: off
      - id: looped
        position: { row: 1, col: 1 }
        label: { en: "Looped", es: "En bucle" }
        loop:
          every_ms: 1500
          steps:
            - { keys: "k" }
            - { keys: "ctrl+shift+alt+pagedown", hold_ms: 500 }
            - { wait_ms: 200 }
            - { keys: "printscreen" }
            - { keys: "volumedown" }
            - { keys: "rshift" }
            - { keys: "ctrl+shift+numenter" }
            - { keys: "f13" }
            - { keys: "tab" }
            - { keys: "a" }
            - { keys: "b" }
            - { keys: "c" }
            - { keys: "d" }
            - { keys: "e" }
            - { keys: "f" }
            - { keys: "g" }
      - { id: open_tools, position: { row: 1, col: 0 }, action: "app.open_folder:tools", label: "Tools" }
      - id: load
        position: { row: 0, col: 2 }
        keys: "f12"
        label: { en: "Load {value} %", es: "Carga {value} %" }
        sublabel: "Of the computer"
        icon: "lucide:cpu"
        style: { color.button.text.rest: "#30323c", color.button.border: "#11121a" }
        show:
          source: system.cpu
          states:
            - { when: { above: 95 }, tone: danger }
            - { when: { above: 90 }, tone: danger }
            - { when: { above: 85 }, tone: warning }
            - { when: { above: 80 }, tone: warning }
            - { when: { below: 40 }, tone: info }
            - { when: { below: 30 }, tone: info }
            - { when: { below: 20 }, tone: success }
            - { when: { below: 10 }, tone: success }
      - id: memory
        position: { row: 1, col: 2 }
        keys: "f13"
        label: { en: "Memory {value} %", es: "Memoria {value} %" }
        sublabel: "Of the computer"
        icon: "lucide:cpu"
        style: { color.button.text.rest: "#30323c", color.button.border: "#11121a" }
        show:
          source: system.memory
          states:
            - { when: { above: 80 }, tone: danger }
            - { when: { below: 10 }, tone: info }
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

/** Displays with room for the settings to grow to what they need, the tallest first. */
const ROOMS = [[1600, 1200], [1920, 1080], [1280, 1024], [1280, 960], [1440, 900], [1600, 900], [1280, 800]];

/** Gives the display one of `ROOMS`, the first it has. */
async function makeRoom() {
  for (const [width, height] of ROOMS) {
    const isMade = await setResolution(width, height).then(() => true, () => false);
    if (isMade) return;
  }
  throw new Error("the display has none of the sizes where the settings fit");
}

for (const [language, tag] of [
  ["de-DE", "de"],
  ["ru-RU", "ru"],
  ["ja-JP", "ja"],
  // The longest names for the tabs of the card.
  ["pl-PL", "pl"],
]) {
  test(`the_editor_fits_with_the_letters_of_windows in ${tag}`, async () => {
    const before = await resolution();
    let plinth;
    try {
      if (before.width < 1280 || before.height < 1024) await makeRoom();
      plinth = await startPlinth({
        template: TEMPLATE,
        files: { "templates/whole.yaml": WHOLE },
        prefs: { last_template: "whole.yaml" },
        settings: true,
        language,
      });
      const { settingsPage: settings } = plinth;
      const hwnd = await settingsWindow(plinth.child.pid);
      await toFront(hwnd);
      // Nothing is looked for by its text: it is in another language.
      await expect(settings.locator("html")).toHaveAttribute("lang", tag);
      // The templates have their section between the panel and the buttons now, so this is the third.
      await settings.locator(".settings-window__menu button").nth(2).click();
      await expect(settings.locator(".editor-card")).toBeVisible();
      /** The window has the size this needs, once nothing is being written: it was one of 1040 × 660 all had to fit in. */
      const itsSize = async (state) => {
        await settings.evaluate(() => document.activeElement?.blur());
        const { inner, out } = await atRest(plinth);
        console.log(`${tag}: ${state}: ${inner.width} × ${inner.height}`);
        expect.soft(out, `${tag}: ${state}: out of the display`).toBeLessThanOrEqual(1);
      };

      const choose = (id) => settings.locator(`.editor-panel [data-button="${id}"]`).click();
      const look = async (state, name) => {
        await itsSize(state);
        await settings.evaluate(async () => {
          await document.fonts.ready;
          await new Promise((done) => requestAnimationFrame(() => requestAnimationFrame(done)));
        });
        await shot(settings, `editor-${tag}-${name}`);
        expect.soft(await settings.evaluate(drawnWrong), `${tag}: ${state}`).toEqual([]);
        expect.soft(await wrapped(settings), `${tag}: ${state}`).toEqual([]);
      };
      /** How many things are said to read badly: the contrast of each is 1 or 1.1, and what they take, 3 and 4.5. */
      const saidBadly = async () =>
        ((await settings.locator(".look-warnings").innerText()).match(/(?<![\d.,])1(?:[.,]\d)?(?!\d)/g) ?? []).length;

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

      await test.step("a macro of sixteen steps on a loop with something wrong", async () => {
        await choose("looped");
        await expect(settings.locator(".step-row")).toHaveCount(16);
        await settings.locator(".step-row input").first().fill("2900");
        await expect(settings.locator(".editor-card .editor__problem")).toBeVisible(TAKEN);
        await look("a macro of sixteen steps on a loop with something wrong", "loop");
        await settings.locator(".editor__foot button").first().click();
        await expect(settings.locator(".editor__foot [role=alert]")).toHaveCount(0);
      });

      await test.step("a button of two states with a name in another language", async () => {
        await choose("full_screen");
        // Both at once, off and on.
        const states = settings.locator(".editor-card button[aria-pressed]:not(.editor-gestures__panel *)");
        await expect(states).toHaveCount(3);
        await look("a button of two states with a name in another language", "states");
        await states.last().click();
        await expect(states.last()).toHaveAttribute("aria-pressed", "true");
        await look("one of its two states", "state");
      });

      await test.step("how a button looks, and the icons there are", async () => {
        await choose("combo");
        await settings.locator(".editor-gestures__one").nth(3).click();
        await expect(settings.locator(".look-panel__icon")).toBeVisible();
        await look("how a button looks", "look");
        await settings.locator(".look-panel__icon button").first().click();
        await expect(settings.locator(".icon-picker__icons button")).toHaveCount(96);
        await look("the list of icons", "icons");
        await settings.locator(".icon-picker [type=search]").fill("espada");
        await expect(settings.locator(".icon-picker__none")).toBeVisible();
        await look("no icon found", "no-icon");
        // With something written, Esc only clears the search.
        // The one before it chooses a file.
        await expect(settings.locator(".icon-picker .settings-window__button")).toHaveCount(2);
        await settings.locator(".icon-picker .settings-window__button").last().click();
        await expect(settings.locator(".icon-picker")).toHaveCount(0);
      });

      // All a look can have at once: its states, and four things that Plinth says are hard to read.
      for (const [id, name, many] of [
        ["full_screen", "two states", 3],
        ["memory", "two limits", 3],
        ["load", "eight limits", 9],
      ]) {
        await test.step(`the whole look of a button of ${name}`, async () => {
          await choose(id);
          await settings.locator(".editor-gestures__one").nth(3).click();
          const states = settings.locator(".editor-card button[aria-pressed]:not(.editor-gestures__panel *)");
          const list = settings.locator(".editor-card select:not(.editor-gestures__panel *)");
          // Beside each other or in a list, as there is room for them.
          await expect(states.or(list).first()).toBeVisible();
          const isList = (await list.count()) === 1;
          await expect(isList ? list.locator("option") : states).toHaveCount(many);
          await expect.poll(saidBadly, TAKEN).toBe(4);
          await look(`the whole look of a button of ${name}`, `whole-${id}`);
          if (isList) await list.selectOption({ index: 1 });
          else {
            await states.last().click();
            await expect(states.last()).toHaveAttribute("aria-pressed", "true");
          }
          await expect.poll(saidBadly, TAKEN).toBe(4);
          await look(`the whole look of a button of ${name}, in one of them`, `whole-${id}-state`);
        });
      }

      await test.step("the theme of the template", async () => {
        await settings.locator(".editor__pages").click();
        await settings.locator('.page-tree [data-key="template"]').click();
        await expect(settings.locator(".pages-pane [role=radio]")).toHaveCount(6);
        // What is behind the panel is under it.
        const more = settings.locator(".pages-pane .page-card button:not([role=radio])");
        await expect(more.first()).toBeVisible();
        for (const one of await more.all()) await expect(one).toBeInViewport({ ratio: 1 });
        await look("the theme of the template", "theme");
        await settings.locator(".editor__pages").click();
        await expect(settings.locator(".pages-pane")).toHaveCount(0);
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

/** A title as long as it can be, for the template and for its game. */
const LONGEST = "Night Shift of the mist, for the hunters";
const longest = (yaml) =>
  yaml.replace(/metadata:\s*\{[^}]*\}/, `metadata: { name: "${LONGEST}", game: "${LONGEST}", version: "1", author: "plinth" }`);

for (const [language, tag] of [
  ["de-DE", "de"],
  ["ru-RU", "ru"],
  ["ja-JP", "ja"],
  ["pl-PL", "pl"],
]) {
  test(`the_library_fits_with_the_letters_of_windows in ${tag}`, async () => {
    const before = await resolution();
    let plinth;
    try {
      if (before.width < 1280 || before.height < 1024) await makeRoom();
      const others = Array.from({ length: 14 }, (_, n) => [`templates/old-${n}.yaml`, WHOLE]);
      const applications = ["Enshrouded", "V Rising", "Discord"].map((name) => ({ program: `${name}.exe`, name, template: "whole.yaml" }));
      plinth = await startPlinth({
        template: TEMPLATE,
        files: { ...Object.fromEntries(others), "templates/whole.yaml": longest(WHOLE), "applications.json": JSON.stringify({ applications }) },
        prefs: { last_template: "whole.yaml" },
        settings: true,
        language,
      });
      const { settingsPage: settings } = plinth;
      const hwnd = await settingsWindow(plinth.child.pid);
      await toFront(hwnd);
      await expect(settings.locator("html")).toHaveAttribute("lang", tag);
      const entries = settings.locator(".settings-window__menu button");
      // With a change that is not saved, which is said of deleting it too.
      await entries.nth(2).click();
      await settings.locator('.editor-panel [data-button="combo"]').click();
      await settings.locator(".editor__name").fill("Atlas");
      await expect(settings.locator(".editor__save")).toBeEnabled(TAKEN);
      await entries.nth(1).click();
      // Those of Plinth are in it too.
      await expect.poll(() => settings.locator(".template-row").count(), TAKEN).toBeGreaterThan(15);

      const look = async (state, name) => {
        await settings.evaluate(() => document.activeElement?.blur());
        const { inner, out } = await atRest(plinth);
        console.log(`${tag}: ${state}: ${inner.width} × ${inner.height}`);
        expect.soft(out, `${tag}: ${state}: out of the display`).toBeLessThanOrEqual(1);
        await settings.evaluate(async () => {
          await document.fonts.ready;
          await new Promise((done) => requestAnimationFrame(() => requestAnimationFrame(done)));
        });
        await shot(settings, `library-${tag}-${name}`);
        expect.soft(await settings.evaluate(drawnWrong), `${tag}: ${state}`).toEqual([]);
      };
      const dialog = settings.locator("dialog[open]");

      await test.step("more templates than fit", async () => {
        const list = settings.locator(".library__groups");
        expect(await list.evaluate((one) => one.scrollHeight > one.clientHeight)).toBe(true);
        await look("more templates than fit", "list");
        await expect(settings.locator(".library__new")).toBeInViewport({ ratio: 1 });
      });
      await test.step("a new one, with a title that is too long", async () => {
        await settings.locator(".library__new").click();
        await dialog.getByRole("textbox").nth(0).fill(`${LONGEST}, too long`);
        await dialog.getByRole("textbox").nth(1).fill(LONGEST);
        await dialog.getByRole("combobox").selectOption("whole.yaml");
        await expect(dialog.getByRole("status")).toBeVisible();
        await look("a new one", "new");
        await settings.keyboard.press("Escape");
        await expect(dialog).toHaveCount(0);
      });
      await test.step("deleting the one on the panel, with all that goes with it", async () => {
        const row = settings.locator(".template-row").filter({ hasText: LONGEST });
        // The last thing of a row is this.
        await row.first().getByRole("button").last().click();
        await expect(dialog.getByRole("listitem")).toHaveCount(4);
        await look("deleting the one on the panel", "delete");
        await settings.keyboard.press("Escape");
        await expect(dialog).toHaveCount(0);
      });
    } finally {
      await plinth?.stop();
      await setResolution(before.width, before.height);
    }
  });
}

/** A lock and a mouse button, on a page and in the sidebar, with the ends of line of Windows. */
const TURNS = [
  'schema_version: "1.0"',
  'metadata: { game: "Desktop", version: "turns", author: "plinth" }',
  "pages:",
  "  - id: main",
  "    components:",
  '      - { id: chord, position: { row: 0, col: 0 }, keys: "a", label: "Chord" }',
  "      # The lock of the page.",
  "      - id: page_lock",
  "        position: { row: 0, col: 1 }",
  '        action: "app.toggle_lock"',
  '        label: "Page lock"   # its name',
  "sidebar:",
  "  default_side: right",
  "  components:",
  '    - { id: lock, position: { row: 0, col: 0 }, action: "app.toggle_lock", label: "Lock" }  # the lock',
  '    - { id: mouse, position: { row: 1, col: 0 }, action: "app.toggle_mouse_guard", label: "Mouse" }',
  "",
].join("\r\n");

test("the_lock_is_seen_on", async () => {
  let plinth;
  try {
    plinth = await startPlinth({
      template: TEMPLATE,
      files: { "templates/turns.yaml": TURNS },
      prefs: { last_template: "turns.yaml" },
      settings: true,
    });
    const { page, settingsPage: settings, dir } = plinth;
    const written = () => readFileSync(join(dir, "templates", "turns.yaml"), "utf8");
    const onPanel = (id, name) => page.locator(`.plinth-button[data-app-action="${id}"]`).filter({ hasText: new RegExp(`^${name}$`) });
    await toFront(await settingsWindow(plinth.child.pid));
    await settings.getByRole("button", { name: "Buttons", exact: true }).click();
    await settings.waitForSelector(".editor");

    // Each one with a name and a colour of its own for being on.
    const card = settings.locator(".editor-card");
    for (const [id, name] of [
      ["page_lock", "Page locked"],
      ["lock", "Locked"],
      ["mouse", "Kept off"],
    ]) {
      await settings.locator(`.editor-panel [data-button="${id}"]`).click();
      await stateOf(settings, "On").click();
      await expect(stateOf(settings, "On")).toHaveAttribute("aria-pressed", "true");
      await card.getByRole("textbox", { name: "Name", exact: true }).fill(name);
      await settings.getByRole("tab", { name: /^Look/ }).click();
      await settings.locator(".colour-list__one", { hasText: /^\s*Background/ }).click();
      const field = settings.getByRole("dialog", { name: "Background", exact: true });
      const code = field.getByRole("textbox", { name: "Code", exact: true });
      await code.fill("#1B4D3E");
      await code.blur();
      await closeColour(field);
      await expect.poll(() => behind(settings.locator(`.editor-panel [data-button="${id}"]`)), TAKEN).toBe("rgb(27, 77, 62)");
    }
    await shot(settings, "editor-lock-on");
    expect(written(), "nothing is written before it is saved").toBe(TURNS);
    await save(settings).click();
    await expect(settings.locator(".editor__status")).toHaveText("Saved. The panel has it now.", TAKEN);
    const after = written();
    expect(after.replaceAll("\r\n", ""), "the ends of line are still those of Windows").not.toContain("\n");
    for (const kept of ["# The lock of the page.", "# its name", "# the lock"]) expect(after).toContain(kept);

    // Turned by either, both locks are seen on. The mouse is let on the panel here, where it is pressed. What is drawn is waited for.
    const isSeen = async (action, name, isOn) => {
      const one = onPanel(action, name);
      await expect(one).toHaveAttribute("aria-pressed", String(isOn), TAKEN);
      const colour = expect.poll(() => behind(one), { ...TAKEN, message: `${name}, ${isOn ? "on" : "off"}` });
      await (isOn ? colour.toBe("rgb(27, 77, 62)") : colour.not.toBe("rgb(27, 77, 62)"));
    };
    const locks = async (isOn) => {
      for (const [off, on] of [
        ["Page lock", "Page locked"],
        ["Lock", "Locked"],
      ]) await isSeen("toggle_lock", isOn ? on : off, isOn);
    };
    await locks(false);
    await isSeen("toggle_mouse_guard", "Mouse", false);
    await settings.getByRole("button", { name: "Panel", exact: true }).click();
    const keeps = settings.getByRole("checkbox", { name: "Keep the mouse off the panel", exact: true });
    await expect(keeps).not.toBeChecked();
    await keeps.click();
    await expect(keeps).toBeChecked();
    await isSeen("toggle_mouse_guard", "Kept off", true);
    await keeps.click();
    await expect(keeps).not.toBeChecked();
    await isSeen("toggle_mouse_guard", "Mouse", false);
    await settings.getByRole("button", { name: "Buttons", exact: true }).click();
    await settings.waitForSelector(".editor");

    // The settings go over the panel: they are taken off it to press there, and come back to undo.
    await minimize(await settingsWindow(plinth.child.pid));
    const lock = await centerOf(page, "Page lock");
    await click(lock.x, lock.y);
    await locks(true);
    await shot(page, "panel-lock-on");
    const other = await centerOf(page, "Locked");
    await click(other.x, other.y);
    await locks(false);

    await toFront(await settingsWindow(plinth.child.pid));
    const undo = settings.getByRole("button", { name: "Undo", exact: true });
    for (let turn = 0; turn < 6; turn += 1) await undo.click();
    await expect(undo).toBeDisabled();
    await save(settings).click();
    await expect(settings.locator(".editor__status")).toHaveText("Saved. The panel has it now.", TAKEN);
    await expect.poll(written, { ...TAKEN, message: "the file is the one there was" }).toBe(TURNS);
    // Without a look of its own it is still seen on, and is called as the button.
    await settings.getByRole("button", { name: "Panel", exact: true }).click();
    await keeps.click();
    await expect(keeps).toBeChecked();
    await expect(onPanel("toggle_mouse_guard", "Mouse")).toHaveAttribute("aria-pressed", "true", TAKEN);
    await expect.poll(() => behind(onPanel("toggle_mouse_guard", "Mouse")), TAKEN).not.toBe("rgb(27, 77, 62)");
  } finally {
    await plinth?.stop();
  }
});
