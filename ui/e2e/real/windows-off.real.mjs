import { setTimeout as pause } from "node:timers/promises";
import { fileURLToPath } from "node:url";

import { expect, test as base } from "@playwright/test";

import { startPlinth } from "./plinth.mjs";
import {
  allWindows,
  bare,
  chord,
  closeWindow,
  drag,
  fileDialog,
  isAbove,
  isMinimized,
  kill,
  LOCKED,
  minimize,
  openCharmap,
  openFolder,
  openNotepad,
  openProperties,
  pin,
  put,
  putResized,
  resolution,
  restore,
  screensOff,
  screensOn,
  setResolution,
  settingsWindow,
  taskbar,
  tellSession,
  toFront,
  UNLOCKED,
  watchFront,
  windowSize,
} from "./windows.mjs";

const TEMPLATE = fileURLToPath(new URL("./panel", import.meta.url));

/** The most a window may be on the panel, from when it is put there. */
const LEAVES_MS = 1_000;
/** How long to look at one that has to stay: by then it would have left several times over. */
const STAYS_MS = 3_000;

/** How long nothing is moved after the displays change, or can be seen again. */
const QUIET_MS = 4_000;
/** Another size of the main display, which a computer of GitHub has. */
const OTHER = { width: 1280, height: 720 };

/** The height of the display of the panel, of those made up: the main one has the rest. */
const PANEL_HEIGHT = 300;

/** Where a window is put, from the corner of the panel: whole on it. */
const SPOT = { x: 100, y: 20, width: 400, height: 200 };

/** Scan codes, with those after 0xE0 as `chord` takes them. */
const KEY = { escape: 0x01, ctrl: 0x1d, s: 0x1f, r: 0x13, win: 0x15b, left: 0x14b };

const below = (area, y) => ({ ...area, y: area.y + y });

/** The setting, in the settings of Plinth. */
const setting = (settings) => settings.getByRole("checkbox", { name: "Keep windows off the panel", exact: true });

/**
 * The computer has one display, so its two halves are taken for two: `above` has the panel over the
 * main one, and `under` the other way round, with the taskbar on the panel's. The panel is `tall` pixels high.
 */
async function madeUp(tall = PANEL_HEIGHT) {
  const { width, height } = await resolution();
  const rest = height - tall;
  return {
    width,
    above: `panel=0,0,${width},${tall};main=0,${tall},${width},${rest}`,
    under: `panel=0,${rest},${width},${tall};main=0,0,${width},${rest}`,
    panelUnder: rest,
  };
}

/** What a test opens, and the window in front all along. Everything is closed even if it fails, and Plinth first. */
const test = base.extend({
  // Playwright reads the first parameter: it has to be a pattern.
  desk: async ({}, use) => {
    const plinths = [];
    const programs = [];
    const front = await watchFront();
    const program = (open) => async () => {
      const opened = await open();
      programs.push(() => kill(opened.pid));
      return opened.hwnd;
    };
    try {
      await use({
        front,
        plinth: async (options) => {
          const plinth = await startPlinth({ template: TEMPLATE, ...options });
          plinths.push(plinth.stop);
          return plinth;
        },
        charmap: program(openCharmap),
        notepad: program(openNotepad),
        /** To close the window `hwnd`, of a program that goes on without it. */
        closes: (hwnd) => void programs.push(() => closeWindow(hwnd)),
      });
    } finally {
      const failures = [];
      for (const close of [...plinths, ...programs.reverse(), front.stop]) {
        await close().catch((error) => failures.push(error));
      }
      if (failures.length > 0) throw failures[0];
    }
  },
});

test.describe.configure({ timeout: 120_000 });

/** Puts `hwnd` on the panel, and it leaves in time for `to`, with its size. */
async function expectLeaves(hwnd, on, to) {
  const seen = await put(hwnd, on, 5_000);
  expect(seen.put, "it was put on the panel").toEqual(on);
  expect(seen.after, "it was moved").not.toBeNull();
  expect(seen.after).toBeLessThanOrEqual(LEAVES_MS);
  expect(seen.now).toEqual(to);
}

/** Puts `hwnd` on the panel, and nobody moves it. */
async function expectStays(hwnd, on, what) {
  const seen = await put(hwnd, on, STAYS_MS);
  expect(seen.put.y, `${what} was put on the panel`).toBe(on.y);
  expect(seen.now, `${what} stays`).toEqual(seen.put);
}

/** Every window there was in front since `from`. */
const inFront = (front, from) => front.seen(from).map(({ hwnd }) => hwnd);

test("a window that falls on the panel goes to the main display, and the one in front is the same", async ({ desk }) => {
  const { above } = await madeUp();
  const charmap = await desk.charmap();
  const notepad = await desk.notepad();
  await desk.plinth({ displays: above, prefs: { keep_windows_off: true } });

  await test.step("behind another one", async () => {
    await toFront(notepad);
    const from = Date.now();
    await expectLeaves(charmap, SPOT, below(SPOT, PANEL_HEIGHT));
    // What it could bring to the front would come with it or right after.
    await pause(500);
    expect(inFront(desk.front, from)).toEqual([notepad]);
    expect(await isAbove(notepad, charmap), "it arrives behind what it was behind").toBe(true);
  });

  await test.step("the one in front", async () => {
    await toFront(charmap);
    const from = Date.now();
    await expectLeaves(charmap, SPOT, below(SPOT, PANEL_HEIGHT));
    await pause(500);
    expect(inFront(desk.front, from)).toEqual([charmap]);
  });
});

test("with the setting off a window stays on the panel, and leaves as it is turned on", async ({ desk }) => {
  const { above } = await madeUp();
  const charmap = await desk.charmap();
  const { settingsPage } = await desk.plinth({
    displays: above,
    settings: true,
    prefs: { keep_windows_off: false },
  });
  await expect(setting(settingsPage)).not.toBeChecked();
  await expectStays(charmap, SPOT, "the window");

  // Looked at from before the setting is turned on, and known to be by its new place.
  const beside = { ...SPOT, x: SPOT.x + 40 };
  const looking = put(charmap, beside, 20_000);
  await expect.poll(async () => (await windowSize(charmap)).x, { timeout: 15_000 }).toBe(beside.x);
  const asked = Date.now();
  // It is drawn as on once Plinth answers, a moment after the click.
  await setting(settingsPage).click();
  await expect(setting(settingsPage)).toBeChecked();
  const { at, now } = await looking;
  expect(at, "it was moved").not.toBeNull();
  expect(at - asked).toBeGreaterThanOrEqual(0);
  expect(at - asked).toBeLessThanOrEqual(LEAVES_MS);
  expect(now).toEqual(below(beside, PANEL_HEIGHT));
});

test("the windows of Plinth and one always on top stay on the panel", async ({ desk }) => {
  const { above } = await madeUp();
  const charmap = await desk.charmap();
  const notepad = await desk.notepad();
  const plinth = await desk.plinth({ displays: above, settings: true, prefs: { keep_windows_off: true } });
  await expect(setting(plinth.settingsPage)).toBeChecked();

  const panel = await plinth.hwnd();
  const before = await windowSize(panel);
  await expectStays(await settingsWindow(plinth.child.pid), { ...SPOT, x: 0, y: 0 }, "Plinth settings");
  await pin(notepad);
  await expectStays(notepad, SPOT, "the Notepad on top");
  expect(await windowSize(panel), "the panel stays").toEqual(before);

  // Another one does leave: the guard was there all along.
  await expectLeaves(charmap, SPOT, below(SPOT, PANEL_HEIGHT));
});

test("the taskbar stays on the panel", async ({ desk }) => {
  const { under, panelUnder } = await madeUp();
  const charmap = await desk.charmap();
  const bar = await taskbar();
  const before = await windowSize(bar);
  expect(before.y, "it is on the display of the panel").toBeGreaterThanOrEqual(panelUnder);
  await desk.plinth({ displays: under, prefs: { keep_windows_off: true } });

  await expectLeaves(charmap, below(SPOT, panelUnder), SPOT);
  await pause(STAYS_MS);
  expect(await windowSize(bar)).toEqual(before);
});

test("with a single display, which is the main one, nothing is moved", async ({ desk }) => {
  const { width, height } = await resolution();
  const charmap = await desk.charmap();
  const plinth = await desk.plinth({
    settings: true,
    prefs: { monitor: "\\\\.\\DISPLAY1", full_screen: true, keep_windows_off: true },
  });
  await expect(setting(plinth.settingsPage)).toBeChecked();
  // Or it would stay only because the panel is a window.
  expect(await windowSize(await plinth.hwnd())).toEqual({ x: 0, y: 0, width, height });

  await expectStays(charmap, SPOT, "the window");
});

test("a window that was on the panel before Plinth opens goes as it does", async ({ desk }) => {
  const { above } = await madeUp();
  const charmap = await desk.charmap();
  expect((await put(charmap, SPOT, STAYS_MS)).now, "nobody moves it yet").toEqual(SPOT);

  await desk.plinth({ displays: above, prefs: { keep_windows_off: true } });

  await pause(LEAVES_MS);
  expect(await windowSize(charmap)).toEqual(below(SPOT, PANEL_HEIGHT));
});

test("the dialog of an application leaves, and the window it belongs to stays", async ({ desk }) => {
  const { above } = await madeUp();
  const notepad = await desk.notepad();
  const { pid } = desk.front.now();
  const plinth = await desk.plinth({ displays: above, prefs: { keep_windows_off: true } });
  // The panel is always on top, and could be over the Notepad.
  await minimize(await plinth.hwnd());
  const home = { x: 300, y: PANEL_HEIGHT + 40, width: 500, height: 300 };
  expect((await put(notepad, home, 0)).put).toEqual(home);
  await toFront(notepad);
  await chord(KEY.ctrl, KEY.s);
  const dialog = await fileDialog(pid);
  expect(dialog.owner, "it belongs to the Notepad").toBe(notepad);

  // It may not be made as small as it is asked.
  const seen = await put(dialog.hwnd, { x: 100, y: 0, width: 500, height: 280 }, 5_000);
  expect(seen.put.height, "most of it is on the panel").toBeLessThan(2 * PANEL_HEIGHT);
  expect(seen.after, "it was moved").not.toBeNull();
  expect(seen.after).toBeLessThanOrEqual(LEAVES_MS);
  expect(seen.now).toMatchObject({ x: 100, y: PANEL_HEIGHT, width: seen.put.width });
  expect(await windowSize(notepad), "the Notepad stays").toEqual(home);
});

test("the dialogs of the Explorer leave", async ({ desk }) => {
  const { above } = await madeUp();
  const plinth = await desk.plinth({ displays: above, prefs: { keep_windows_off: true } });
  await minimize(await plinth.hwnd());

  /** The dialog that `open` opens over the window `before`, off the panel once it is put there. */
  const leaves = async (what, before, open) => {
    await open();
    try {
      await expect.poll(() => desk.front.now().hwnd, { message: `${what} opens`, timeout: 15_000 }).not.toBe(before);
    } catch (error) {
      error.message += `\nThe windows there are:\n${await allWindows()}`;
      throw error;
    }
    // Another may be in front for a moment while it opens.
    await pause(1_000);
    const { hwnd, program, kind } = desk.front.now();
    desk.closes(hwnd);
    // To be read in the output: Windows says nowhere what these are.
    console.log(`the class of ${what}: ${kind}, of ${program}`);
    expect(program, `the program of ${what}, a window ${kind}`).toBe("explorer.exe");
    const { width, height } = await windowSize(hwnd);
    const seen = await put(hwnd, { x: 100, y: 0, width, height }, 5_000);
    expect(seen.after, `${what} was moved`).not.toBeNull();
    expect(seen.after).toBeLessThanOrEqual(LEAVES_MS);
    expect(seen.now).toMatchObject({ x: 100, y: PANEL_HEIGHT });
  };

  await test.step("Run", () => leaves("Run", desk.front.now().hwnd, () => chord(KEY.win, KEY.r)));
  await test.step("Properties", async () => {
    const folder = await openFolder();
    desk.closes(folder);
    await leaves("Properties", folder, () => openProperties(folder));
  });
});

test("a window that is dragged is moved only once it is dropped, and by where most of it is", async ({ desk }) => {
  const { above } = await madeUp();
  const charmap = await desk.charmap();
  const plinth = await desk.plinth({ displays: above, prefs: { keep_windows_off: true } });
  await minimize(await plinth.hwnd());
  const home = below(SPOT, PANEL_HEIGHT);
  const drop = async (at) => {
    expect((await put(charmap, home, 0)).put).toEqual(home);
    const seen = await drag(charmap, at, { hold: STAYS_MS, ms: STAYS_MS });
    expect(seen.held, "it was dragged there").toEqual({ ...home, x: at.x, y: at.y });
    expect(seen.strayed, "it goes nowhere on its own while it is held").toBe(false);
    return seen;
  };

  await test.step("on the panel", async () => {
    const { now, after } = await drop({ x: SPOT.x + 40, y: SPOT.y });
    expect(after, "it was moved").not.toBeNull();
    expect(after).toBeLessThanOrEqual(LEAVES_MS);
    expect(now).toEqual({ ...home, x: SPOT.x + 40 });
  });

  // Of its 200 rows, 110 on the panel and then 90.
  await test.step("with more than half of it on the panel", async () => {
    const { now, after } = await drop({ x: SPOT.x, y: PANEL_HEIGHT - 110 });
    expect(after, "it was moved").not.toBeNull();
    expect(after).toBeLessThanOrEqual(LEAVES_MS);
    expect(now.y).toBeGreaterThanOrEqual(PANEL_HEIGHT);
  });
  await test.step("with less than half", async () => {
    const { held, now } = await drop({ x: SPOT.x, y: PANEL_HEIGHT - 90 });
    expect(now, "it stays where it was dropped").toEqual(held);
  });
});

test("a window leaves the panel as many times as it is dropped there", async ({ desk }) => {
  const { above } = await madeUp();
  const charmap = await desk.charmap();
  const plinth = await desk.plinth({ displays: above, prefs: { keep_windows_off: true } });
  await minimize(await plinth.hwnd());
  const home = below(SPOT, PANEL_HEIGHT);

  // One that comes back on its own is left at the fourth in a minute.
  for (let time = 1; time <= 4; time++) {
    expect((await put(charmap, home, 0)).put).toEqual(home);
    const { after } = await drag(charmap, SPOT, { hold: 700, ms: LEAVES_MS });
    expect(after, `it was moved, the time ${time}`).not.toBeNull();
  }
});

test("a minimized window stays minimized, and leaves the panel when it is opened", async ({ desk }) => {
  const { above } = await madeUp();
  const charmap = await desk.charmap();
  expect((await put(charmap, SPOT, 0)).put).toEqual(SPOT);
  await minimize(charmap);
  await desk.plinth({ displays: above, prefs: { keep_windows_off: true } });

  await pause(STAYS_MS);
  expect(await isMinimized(charmap)).toBe(true);
  await restore(charmap);
  await pause(LEAVES_MS);
  expect(await isMinimized(charmap)).toBe(false);
  expect(await windowSize(charmap)).toEqual(below(SPOT, PANEL_HEIGHT));
});

test("a window snapped to a side arrives with its normal size", async ({ desk }) => {
  // Snapped, it takes the whole height of the computer: most of it has to be on the panel.
  const tall = 500;
  const { above, width } = await madeUp(tall);
  const notepad = await desk.notepad();
  expect((await put(notepad, SPOT, 0)).put).toEqual(SPOT);
  await toFront(notepad);
  await chord(KEY.win, KEY.left);
  await expect.poll(async () => (await windowSize(notepad)).height, { timeout: 10_000 }).toBeGreaterThan(tall);
  expect((await windowSize(notepad)).width, "it is snapped, not maximized").toBeLessThan(width * 0.75);
  // Windows offers what to put on the other side.
  await chord(KEY.escape);

  await desk.plinth({ displays: above, prefs: { keep_windows_off: true } });

  await pause(LEAVES_MS);
  expect(await windowSize(notepad)).toEqual(below(SPOT, tall));
});

test("a window without a title that covers the panel stays, and a smaller one leaves", async ({ desk }) => {
  const { above, width } = await madeUp();
  const charmap = await desk.charmap();
  await bare(charmap);
  await desk.plinth({ displays: above, prefs: { keep_windows_off: true } });

  const whole = { x: 0, y: 0, width, height: PANEL_HEIGHT };
  const seen = await put(charmap, whole, STAYS_MS);
  expect(seen.put, "it covers the panel").toEqual(whole);
  expect(seen.now, "it stays").toEqual(whole);
  // It stayed for what it covers, and not for what it is.
  await expectLeaves(charmap, SPOT, below(SPOT, PANEL_HEIGHT));
});

test("after the displays change a window stays on the panel for a while, and then leaves", async ({ desk }) => {
  const { above } = await madeUp();
  const before = await resolution();
  expect(before, "the display has to change").not.toEqual(OTHER);
  const charmap = await desk.charmap();
  await desk.plinth({ displays: above, prefs: { keep_windows_off: true } });
  // The guard is there, and waits for nothing.
  await expectLeaves(charmap, SPOT, below(SPOT, PANEL_HEIGHT));

  try {
    const seen = await putResized(charmap, SPOT, 10_000, OTHER);
    expect(seen.put, "it was put on the panel").toEqual(SPOT);
    expect(seen.after, "it was moved").not.toBeNull();
    // The change itself takes a while: by the first alone, one that does not wait could pass.
    expect(seen.at - seen.changing).toBeGreaterThanOrEqual(QUIET_MS);
    expect(seen.after, "it waits").toBeGreaterThan(QUIET_MS - LEAVES_MS);
    expect(seen.now).toEqual(below(SPOT, PANEL_HEIGHT));
  } finally {
    await setResolution(before.width, before.height);
  }
});

for (const [what, hide, show] of [
  ["the displays off", screensOff, screensOn],
  ["the session locked", (pid) => tellSession(pid, LOCKED), (pid) => tellSession(pid, UNLOCKED)],
]) {
  test(`with ${what} a window stays on the panel, and leaves a while after`, async ({ desk }) => {
    const { above } = await madeUp();
    const charmap = await desk.charmap();
    const { child } = await desk.plinth({ displays: above, prefs: { keep_windows_off: true } });
    await expectLeaves(charmap, SPOT, below(SPOT, PANEL_HEIGHT));

    try {
      await hide(child.pid);
      // Windows tells it a moment later.
      await pause(1_000);
      // Longer than it waits once they can be seen: it is not that wait what keeps it.
      const hidden = await put(charmap, SPOT, QUIET_MS + STAYS_MS);
      expect(hidden.put, "it was put on the panel").toEqual(SPOT);
      expect(hidden.after, "nobody moves it").toBeNull();

      // Looked at from before, and known to be by its new place.
      const beside = { ...SPOT, x: SPOT.x + 40 };
      const looking = put(charmap, beside, 25_000);
      await expect.poll(async () => (await windowSize(charmap)).x, { timeout: 15_000 }).toBe(beside.x);
      const showing = Date.now();
      await show(child.pid);
      const shown = Date.now();
      const { at, now } = await looking;
      expect(at, "it was moved").not.toBeNull();
      expect(at - showing).toBeGreaterThanOrEqual(QUIET_MS);
      // PowerShell takes a while to start: by that alone, one that does not wait could pass.
      expect(at - shown, "it waits").toBeGreaterThan(QUIET_MS - LEAVES_MS);
      expect(now).toEqual(below(beside, PANEL_HEIGHT));
    } finally {
      await show(child.pid);
    }
  });
}
