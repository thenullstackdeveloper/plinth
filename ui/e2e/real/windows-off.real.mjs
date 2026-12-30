import { setTimeout as pause } from "node:timers/promises";
import { fileURLToPath } from "node:url";

import { expect, test as base } from "@playwright/test";

import { startPlinth } from "./plinth.mjs";
import {
  isAbove,
  kill,
  openCharmap,
  openNotepad,
  pin,
  put,
  resolution,
  settingsWindow,
  taskbar,
  toFront,
  watchFront,
  windowSize,
} from "./windows.mjs";

const TEMPLATE = fileURLToPath(new URL("./panel", import.meta.url));

/** The most a window may be on the panel, from when it is put there. */
const LEAVES_MS = 1_000;
/** How long to look at one that has to stay: by then it would have left several times over. */
const STAYS_MS = 3_000;

/** The height of the display of the panel, of those made up: the main one has the rest. */
const PANEL_HEIGHT = 300;

/** Where a window is put, from the corner of the panel: whole on it. */
const SPOT = { x: 100, y: 20, width: 400, height: 200 };

const below = (area, y) => ({ ...area, y: area.y + y });

/** The setting, in the settings of Plinth. */
const setting = (settings) => settings.getByRole("checkbox", { name: "Keep windows off the panel", exact: true });

/**
 * The computer has one display, so its two halves are taken for two: `above` has the panel over the
 * main one, and `under` the other way round, with the taskbar on the panel's.
 */
async function madeUp() {
  const { width, height } = await resolution();
  const rest = height - PANEL_HEIGHT;
  return {
    above: `panel=0,0,${width},${PANEL_HEIGHT};main=0,${PANEL_HEIGHT},${width},${rest}`,
    under: `panel=0,${rest},${width},${PANEL_HEIGHT};main=0,0,${width},${rest}`,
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
