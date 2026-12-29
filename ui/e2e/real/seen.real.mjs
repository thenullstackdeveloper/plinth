import { cpSync, mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { setTimeout as pause } from "node:timers/promises";
import { fileURLToPath } from "node:url";

import { expect, test as base } from "@playwright/test";

import { centerOf, DATA_ROOT, drawn, drawsAgain, shot, startPlinth, stopsDrawing } from "./plinth.mjs";
import {
  click,
  foreground,
  isMinimized,
  kill,
  LOCKED,
  minimize,
  notepadText,
  openNotepad,
  restore,
  screensOff,
  screensOn,
  tellSession,
  touch,
  touchAndScreensOff,
  touchAndTellSession,
  UNLOCKED,
} from "./windows.mjs";

/** Lights that move behind the whole panel, at 15 frames a second. */
const LIGHTS = fileURLToPath(
  new URL("../../../crates/plinth-tauri/tests/reference/theme-cristal-motion/bokeh.webp", import.meta.url),
);

/** How long to wait before saying that something did not happen, and between two looks at the lights. */
const QUIET_MS = 700;
/** The limit of what types, which takes well under a second to do. */
const TYPED = { timeout: 5_000 };
/** Between two keys of `Repeat`: less than `QUIET_MS`, and more than a short touch. */
const REPEAT_MS = 300;
/**
 * Between two rounds of `Loop`: a key that is sent switches the displays on, so there has to be
 * time to see the panel hidden between two.
 */
const LOOP_MS = 10_000;
/** The longest a template may ask for, so the displays are off well before it. */
const LONG_PRESS_MS = 1_500;

/** The background that moves, as a line of the template. */
const MOVING = 'panel_background: { image: "bokeh.webp" }\n';
/** The second row is empty: only the background is there. */
const TEMPLATE = `schema_version: "1.0"
metadata: { game: "Desktop", version: "seen", author: "plinth" }
${MOVING}gestures: { long_press_ms: ${LONG_PRESS_MS} }
grid: { rows: 2, cols: 5 }
pages:
  - id: first
    components:
      - { id: hold, position: { row: 0, col: 0 }, hold: "w", label: "Hold" }
      - { id: loop, position: { row: 0, col: 1 }, loop: { keys: "f", every_ms: ${LOOP_MS} }, label: "Loop" }
      - { id: repeat, position: { row: 0, col: 2 }, repeat: { keys: "r", every_ms: ${REPEAT_MS} }, label: "Repeat" }
      - { id: long, position: { row: 0, col: 3 }, keys: "p", long_press: { keys: "l" }, label: "Long" }
      - { id: open_tools, position: { row: 0, col: 4 }, action: "app.open_folder:tools", label: "Tools" }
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
          - { id: clock, position: { row: 0, col: 1 }, label: "{value}", show: { source: clock, params: { format: "HH:mm:ss" } } }
sidebar:
  default_side: right
  components:
    - { id: lock, position: { row: 0, col: 0 }, action: "app.toggle_lock", label: "Lock" }
    - { id: quit, position: { row: 1, col: 0 }, action: "app.quit", label: "Quit" }
`;

/** The real panel, with a Notepad in front of the other windows. It ends with the displays on and both closed even if the test fails. */
const test = base.extend({
  /** Whether the background moves. */
  moving: [true, { option: true }],
  desk: async ({ moving }, use) => {
    const dir = mkdtempSync(join(DATA_ROOT, "seen-"));
    const template = join(dir, "seen");
    mkdirSync(template);
    writeFileSync(join(template, "template.yaml"), moving ? TEMPLATE : TEMPLATE.replace(MOVING, ""));
    if (moving) cpSync(LIGHTS, join(template, "bokeh.webp"));
    try {
      const plinth = await startPlinth({ template, prefs: { motion: "always" } });
      try {
        const notepad = await openNotepad();
        try {
          await use({ page: plinth.page, notepad, pid: plinth.child.pid, hwnd: plinth.hwnd });
        } finally {
          try {
            await screensOn();
          } finally {
            await kill(notepad.pid);
          }
        }
      } finally {
        await plinth.stop();
      }
    } finally {
      rmSync(dir, { recursive: true, force: true, maxRetries: 20, retryDelay: 250 });
    }
  },
});

test.describe.configure({ timeout: 180_000 });

const button = (page, name) => page.getByRole("button", { name, exact: true });

/** A real click on the button `name`. */
async function press(page, name) {
  const { x, y } = await centerOf(page, name);
  await click(x, y);
}

/** Until the change of page or of folder has ended, and the only page left is the one the strip calls `where`. */
async function settledOn(page, where) {
  await expect(page.getByRole("img", { name: where, exact: true })).toBeVisible();
  await expect(page.locator(".page-slide")).toHaveCount(1);
}

/** The labels of the buttons that hold a key or run a loop. It waits for no frame, so it works while the panel is hidden. */
const active = (page) =>
  page.evaluate(() => [...document.querySelectorAll("button[data-active]")].map((each) => each.textContent));

/** The time the panel says, read as `active` is. */
const clock = (page) => page.evaluate(() => document.querySelector("[data-readout]").textContent);

/** Whether the background looks different after a while, where nothing covers it: the left of the empty row. */
async function lightsMove(page) {
  const clip = await page.evaluate(() => ({
    x: 0,
    y: Math.round(innerHeight * 0.6),
    width: Math.round(innerWidth * 0.2),
    height: Math.round(innerHeight * 0.4),
  }));
  const before = await page.screenshot({ clip });
  await pause(QUIET_MS);
  return !before.equals(await page.screenshot({ clip }));
}

/** The lights move: the picture may take a moment to be there. */
const expectLightsToMove = (page) =>
  expect.poll(() => lightsMove(page), { timeout: 10_000, message: "the lights move" }).toBe(true);

test("with the displays off the panel is not drawn, and it comes back by itself", async ({
  desk: { page, notepad },
}) => {
  await press(page, "Tools");
  await settledOn(page, "Folder Tools");
  await expectLightsToMove(page);
  expect(await drawn(page, 3_000)).toBeGreaterThan(60);
  expect(await foreground()).toBe(notepad.hwnd);

  await screensOff();
  await stopsDrawing(page);
  const time = await clock(page);
  expect(await drawn(page, 3_000)).toBeLessThan(10);
  // What it says goes on: only the drawing stops.
  expect(await clock(page)).not.toBe(time);

  await screensOn();
  await drawsAgain(page);
  expect(await drawn(page, 3_000)).toBeGreaterThan(60);
  await expectLightsToMove(page);
  await settledOn(page, "Folder Tools");
  await expect(button(page, "Back")).toBeVisible();
  expect(await foreground()).toBe(notepad.hwnd);
  await shot(page, "seen-again");
});

test.describe("over a background that does not move", () => {
  test.use({ moving: false });

  test("the glow of a loop is not drawn either", async ({ desk: { page, notepad } }) => {
    await press(page, "Loop");
    await expect.poll(() => notepadText(notepad.hwnd), TYPED).toBe("f");
    await expect.poll(() => active(page)).toEqual(["Loop"]);
    // With nothing at all in motion there is nothing to draw, and the count would go on.
    expect(await page.evaluate(() => document.getAnimations().length)).toBeGreaterThan(0);

    await screensOff();
    await stopsDrawing(page);

    await screensOn();
    await drawsAgain(page);
  });
});

test("a held key and a loop go on with the displays off", async ({ desk: { page, notepad } }) => {
  await press(page, "Hold");
  await expect.poll(() => notepadText(notepad.hwnd), TYPED).toBe("w");
  await press(page, "Loop");
  await expect.poll(() => notepadText(notepad.hwnd), TYPED).toBe("wf");
  await expect.poll(() => active(page)).toEqual(["Hold", "Loop"]);

  await screensOff();
  await stopsDrawing(page);
  // Hidden before the next round: the one that comes now was sent with the displays off.
  expect(await notepadText(notepad.hwnd)).toBe("wf");
  expect(await active(page)).toEqual(["Hold", "Loop"]);

  await expect.poll(() => notepadText(notepad.hwnd), { timeout: LOOP_MS + 5_000 }).toBe("wff");
  expect(await active(page)).toEqual(["Hold", "Loop"]);
  expect(await foreground()).toBe(notepad.hwnd);

  // They are still theirs to stop.
  await screensOn();
  await drawsAgain(page);
  await settledOn(page, "Page 1 of 2");
  await press(page, "Hold");
  await expect.poll(() => active(page)).toEqual(["Loop"]);
  await press(page, "Loop");
  await expect.poll(() => active(page)).toEqual([]);
});

test("a finger that was down when it hid leaves nothing behind", async ({ desk: { page, notepad } }) => {
  await page.evaluate(() => {
    window.pointersDown = [];
    window.addEventListener("pointerdown", (e) => window.pointersDown.push(e.pointerType), true);
  });
  const repeat = await centerOf(page, "Repeat");
  const long = await centerOf(page, "Long");
  const text = () => notepadText(notepad.hwnd);
  let typed = "";

  await test.step("on a repeat", async () => {
    let lifted = false;
    // Far longer than all that happens until it lifts.
    const finger = touch(repeat.x, repeat.y, 12_000).then(() => (lifted = true));
    finger.catch(() => {}); // Told below.
    try {
      await expect.poll(text, { timeout: 10_000, message: "it repeats" }).toMatch(/^rr+$/);

      await screensOff();

      // Two looks further apart than its keys that see the same: it has stopped.
      await expect
        .poll(
          async () => {
            const before = typed;
            typed = await text();
            return typed === before;
          },
          { timeout: 8_000, intervals: [QUIET_MS], message: "it stops" },
        )
        .toBe(true);
      await pause(QUIET_MS);
      expect(await text()).toBe(typed);
      expect(lifted, "the finger is still down").toBe(false);
      await finger;
    } finally {
      await finger.catch(() => {});
    }
    await pause(QUIET_MS);
    expect(await text(), "the lift sends nothing").toBe(typed);
    expect(await active(page)).toEqual([]);

    await screensOn();
    await drawsAgain(page);
    expect(await text(), "nor does coming back").toBe(typed);
    await touch(repeat.x, repeat.y, 60);
    typed += "r";
    await expect.poll(text, TYPED).toBe(typed);
    await pause(QUIET_MS);
    expect(await text()).toBe(typed);
  });

  await test.step("on a long press", async () => {
    await touchAndScreensOff(long.x, long.y, 3 * LONG_PRESS_MS, 200);
    await pause(QUIET_MS);
    expect(await page.evaluate(() => window.pointersDown)).toEqual(["touch", "touch", "touch"]);
    // Windows lifts the finger as it switches the displays off, hidden or not: a short touch.
    typed += "p";
    expect(await text(), "the long press does not go out").toBe(typed);

    await screensOn();
    await drawsAgain(page);
    await touch(long.x, long.y, 60);
    typed += "p";
    await expect.poll(text, TYPED).toBe(typed);
    // The same finger does send its long press while the panel is seen, so its silence meant something.
    await touch(long.x, long.y, 3 * LONG_PRESS_MS);
    typed += "l";
    await expect.poll(text, TYPED).toBe(typed);
  });
});

test("a notice of a lock and of an unlock", async ({ desk: { page, notepad, pid } }) => {
  await expectLightsToMove(page);
  expect(await drawn(page, 1_000)).toBeGreaterThan(20);

  await test.step("alone", async () => {
    await tellSession(pid, LOCKED);
    await stopsDrawing(page);
    expect(await drawn(page, 3_000)).toBeLessThan(10);

    await tellSession(pid, UNLOCKED);
    await drawsAgain(page);
    expect(await drawn(page, 3_000)).toBeGreaterThan(60);
  });

  await test.step("with the displays off too", async () => {
    await screensOff();
    await stopsDrawing(page);
    await tellSession(pid, LOCKED);
    await tellSession(pid, UNLOCKED);
    expect(await drawn(page, 1_500), "unlocked, with the displays still off").toBeLessThan(10);

    await tellSession(pid, LOCKED);
    await screensOn();
    expect(await drawn(page, 1_500), "the displays on, and still locked").toBeLessThan(10);

    await tellSession(pid, UNLOCKED);
    await drawsAgain(page);
  });
  await expectLightsToMove(page);
  expect(await foreground()).toBe(notepad.hwnd);
});

test("a finger that is down when the notice of a lock comes leaves nothing behind", async ({
  desk: { page, notepad, pid },
}) => {
  await page.evaluate(() => {
    window.pointers = [];
    for (const type of ["pointerdown", "pointerup", "pointercancel"]) {
      window.addEventListener(type, (e) => window.pointers.push(`${e.pointerType} ${type}`), true);
    }
  });
  /** What the page has seen of the fingers, to tell with what was sent. */
  const pointers = () => page.evaluate(() => window.pointers);
  const downs = async () => (await pointers()).filter((each) => each === "touch pointerdown").length;
  const repeat = await centerOf(page, "Repeat");
  const long = await centerOf(page, "Long");
  const text = () => notepadText(notepad.hwnd);
  let typed = "";
  /** Nothing but `typed` has been sent. */
  const expectNothingMore = async (when) =>
    expect(await text(), `${when}; the page saw ${(await pointers()).join(", ")}`).toBe(typed);

  await test.step("on a repeat", async () => {
    let lifted = false;
    // Far longer than all that happens until it lifts.
    const finger = touch(repeat.x, repeat.y, 15_000).then(() => (lifted = true));
    finger.catch(() => {}); // Told below.
    try {
      await expect.poll(text, { timeout: 10_000, message: "it repeats" }).toMatch(/^rr+$/);

      await tellSession(pid, LOCKED);
      await stopsDrawing(page);

      typed = await text();
      await pause(QUIET_MS);
      await expectNothingMore("it has stopped");
      expect(lifted, "the finger is still down").toBe(false);
      await finger;
    } finally {
      await finger.catch(() => {});
    }
    await pause(QUIET_MS);
    await expectNothingMore("the lift sends nothing");
    expect(await active(page)).toEqual([]);

    await tellSession(pid, UNLOCKED);
    await drawsAgain(page);
    await pause(QUIET_MS);
    await expectNothingMore("nor does coming back");
    await touch(repeat.x, repeat.y, 60);
    typed += "r";
    await expect.poll(text, { ...TYPED, message: "it answers the first touch" }).toBe(typed);
    await pause(QUIET_MS);
    await expectNothingMore("one touch, one key");
  });

  await test.step("on a long press", async () => {
    const before = await downs();
    await touchAndTellSession(long.x, long.y, 3 * LONG_PRESS_MS, 200, pid, LOCKED);
    await stopsDrawing(page);
    expect(await downs(), "the finger did go down").toBe(before + 1);
    await expectNothingMore("neither the long press nor the lift sends anything");

    await tellSession(pid, UNLOCKED);
    await drawsAgain(page);
    await pause(QUIET_MS);
    await expectNothingMore("nor does coming back");
    await touch(long.x, long.y, 60);
    typed += "p";
    await expect.poll(text, { ...TYPED, message: "it answers the first touch" }).toBe(typed);
    // The same finger does send its long press while the panel is seen, so its silence meant something.
    await touch(long.x, long.y, 3 * LONG_PRESS_MS);
    typed += "l";
    await expect.poll(text, TYPED).toBe(typed);
  });
});

test("a minimized panel is not drawn", async ({ desk: { page, notepad, hwnd } }) => {
  const panel = await hwnd();
  await expectLightsToMove(page);
  expect(await drawn(page, 3_000)).toBeGreaterThan(60);
  expect(await foreground()).toBe(notepad.hwnd);

  await test.step("alone", async () => {
    await minimize(panel);
    await stopsDrawing(page);
    expect(await drawn(page, 3_000)).toBeLessThan(10);
    expect(await isMinimized(panel), "it stays minimized").toBe(true);
    expect(await foreground()).toBe(notepad.hwnd);

    await restore(panel);
    await drawsAgain(page);
    expect(await drawn(page, 3_000)).toBeGreaterThan(60);
    await expectLightsToMove(page);
    expect(await foreground()).toBe(notepad.hwnd);
    await shot(page, "seen-restored");
  });

  await test.step("what it was doing goes on", async () => {
    await press(page, "Hold");
    await press(page, "Loop");
    await expect.poll(() => notepadText(notepad.hwnd), TYPED).toBe("wf");
    await minimize(panel);
    await stopsDrawing(page);
    await expect.poll(() => notepadText(notepad.hwnd), { timeout: LOOP_MS + 5_000 }).toBe("wff");
    // Unlike displays that are off, a key does not bring it back.
    expect(await drawn(page, 1_500)).toBeLessThan(10);
    expect(await active(page)).toEqual(["Hold", "Loop"]);

    await restore(panel);
    await drawsAgain(page);
    await press(page, "Loop");
    await press(page, "Hold");
    await expect.poll(() => active(page)).toEqual([]);
  });

  await test.step("with the displays off too", async () => {
    await screensOff();
    await stopsDrawing(page);
    await minimize(panel);
    await screensOn();
    expect(await drawn(page, 1_500), "the displays on, and still minimized").toBeLessThan(10);
    expect(await isMinimized(panel), "it stays minimized").toBe(true);

    await restore(panel);
    await drawsAgain(page);
  });
});

test("what changes meanwhile is there when it comes back", async ({ desk: { page } }) => {
  await expectLightsToMove(page);
  const quit = page.getByRole("alertdialog", { name: "Quit Plinth?", exact: true });
  const refused = page.getByRole("alert");
  await press(page, "Quit");
  await expect(quit).toBeVisible();
  await expect(refused).toHaveCount(0);

  await screensOff();
  await stopsDrawing(page);
  await page.evaluate(async () => {
    const { invoke } = window.__TAURI_INTERNALS__;
    await invoke("set_motion", { motion: "reduced" });
    // As the tray tells of a template that does not load.
    await invoke("plugin:event|emit", {
      event: "template-error",
      payload: { name: "broken", message: "two buttons share a cell", original: null },
    });
  });
  expect(await drawn(page, 1_000), "none of it brings the panel back").toBeLessThan(10);

  await screensOn();
  await drawsAgain(page);
  await expect(page.locator(".panel")).toHaveAttribute("data-motion", "reduced");
  await expect(quit).toBeVisible();
  await expect(refused).toContainText("`broken` did not load");
  await expect(refused).toContainText("two buttons share a cell");
  await shot(page, "seen-changed");
  expect(await lightsMove(page), "the lights move with motion reduced").toBe(false);
});
