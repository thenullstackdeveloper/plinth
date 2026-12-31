import { expect, test, type CDPSession, type Locator, type Page } from "@playwright/test";

import { app, calls, emitInUse, emitTemplatePicked, type FakeOptions, game, installFakeBackend, REPEAT_TEMPLATE } from "./fakeBackend";
import { box, openWithTheClockStopped } from "./gestures";

// A touch screen, as the panel's on Windows.
test.use({ hasTouch: true });

/** The centre of the button named `name`. */
async function centreOf(page: Page, name: string) {
  return middleOf(page.getByRole("button", { name }));
}

/** The centre of `locator`. */
async function middleOf(locator: Locator) {
  const b = await box(locator);
  return { x: b.x + b.width / 2, y: b.y + b.height / 2 };
}

/** A session that sends real touches; without `maxTouchPoints` Chromium keeps a single one. */
async function touchScreen(page: Page): Promise<CDPSession> {
  const cdp = await page.context().newCDPSession(page);
  await cdp.send("Emulation.setTouchEmulationEnabled", { enabled: true, maxTouchPoints: 5 });
  return cdp;
}

/** How every pointer that went down ended, `pointerup` or `pointercancel`, seen on the window. */
async function recordLifts(page: Page): Promise<void> {
  await page.evaluate(() => {
    const lifts: string[] = [];
    (window as unknown as { lifts: string[] }).lifts = lifts;
    for (const type of ["pointerup", "pointercancel"]) {
      window.addEventListener(type, (e) => lifts.push(`${(e as PointerEvent).pointerType} ${e.type}`), true);
    }
  });
}

function lifts(page: Page): Promise<string[]> {
  return page.evaluate(() => (window as unknown as { lifts: string[] }).lifts);
}

async function presses(page: Page) {
  return (await calls(page)).filter((c) => c.cmd === "press");
}

test.beforeEach(async ({ page }) => {
  await installFakeBackend(page);
});

test("a long touch presses once when it lifts", async ({ page }) => {
  await page.goto("/");
  await expect(page.getByRole("button", { name: "Volume up" })).toBeVisible();
  const cdp = await touchScreen(page);
  await recordLifts(page);
  const at = await centreOf(page, "Volume up");

  await cdp.send("Input.dispatchTouchEvent", { type: "touchStart", touchPoints: [{ ...at, id: 0 }] });
  await page.waitForTimeout(1500);
  // Held: nothing has pressed yet.
  expect(await presses(page)).toEqual([]);
  await cdp.send("Input.dispatchTouchEvent", { type: "touchEnd", touchPoints: [] });

  // The finger lifted, it was not cancelled.
  await expect.poll(() => lifts(page)).toEqual(["touch pointerup"]);
  await expect
    .poll(() => presses(page))
    .toEqual([{ cmd: "press", args: { componentId: "volume_up", viewKey: "root/world", touch: true } }]);
  // The view is the one that press answered with: the same page, and no error.
  await expect(page.getByRole("button", { name: "Volume up" })).toBeVisible();
  await expect(page.getByRole("alert")).toHaveCount(0);
  expect((await calls(page)).filter((c) => c.cmd === "navigate")).toEqual([]);
  // Nothing more arrives after the lift.
  await page.waitForTimeout(300);
  expect(await presses(page)).toHaveLength(1);
});

test("a finger held on a button fires its long press", async ({ page }) => {
  await installFakeBackend(page, {
    pages: [[{ ...game("volume_up", "Volume up", 0, 0), longPress: { enabled: true } }, game("volume_down", "Volume down", 0, 1)]],
    pageIds: ["world"],
  });
  await page.goto("/");
  await expect(page.getByRole("button", { name: "Volume up" })).toBeVisible();
  const cdp = await touchScreen(page);
  await recordLifts(page);
  const at = await centreOf(page, "Volume up");

  await cdp.send("Input.dispatchTouchEvent", { type: "touchStart", touchPoints: [{ ...at, id: 0 }] });
  // Held past the 400 ms: the long press goes out with the finger still down.
  await expect
    .poll(() => presses(page))
    .toEqual([{ cmd: "press", args: { componentId: "volume_up", viewKey: "root/world", touch: true, gesture: "longPress" } }]);
  await page.waitForTimeout(300);
  await cdp.send("Input.dispatchTouchEvent", { type: "touchEnd", touchPoints: [] });

  // The finger lifted, it was not cancelled, and the lift is no tap.
  await expect.poll(() => lifts(page)).toEqual(["touch pointerup"]);
  await page.waitForTimeout(300);
  expect(await presses(page)).toHaveLength(1);
});

test("two finger taps fire the double tap", async ({ page }) => {
  await installFakeBackend(page, {
    pages: [[{ ...game("volume_up", "Volume up", 0, 0), doubleTap: { enabled: true } }, game("volume_down", "Volume down", 0, 1)]],
    pageIds: ["world"],
  });
  await openWithTheClockStopped(page);
  await expect(page.getByRole("button", { name: "Volume up" })).toBeVisible();
  const cdp = await touchScreen(page);
  await recordLifts(page);
  const at = await centreOf(page, "Volume up");

  for (let i = 0; i < 2; i++) {
    await cdp.send("Input.dispatchTouchEvent", { type: "touchStart", touchPoints: [{ ...at, id: 0 }] });
    await cdp.send("Input.dispatchTouchEvent", { type: "touchEnd", touchPoints: [] });
  }

  // Both fingers lifted, none was cancelled, and the two are one double tap.
  await expect.poll(() => lifts(page)).toEqual(["touch pointerup", "touch pointerup"]);
  await expect
    .poll(() => presses(page))
    .toEqual([{ cmd: "press", args: { componentId: "volume_up", viewKey: "root/world", touch: true, gesture: "doubleTap" } }]);
  // No tap comes after the window.
  await page.clock.runFor(500);
  expect(await presses(page)).toHaveLength(1);
});

test("two fingers on two buttons press both", async ({ page }) => {
  await page.goto("/");
  await expect(page.getByRole("button", { name: "Volume up" })).toBeVisible();
  const cdp = await touchScreen(page);
  await recordLifts(page);
  const volumeUp = await centreOf(page, "Volume up");
  const volume_down = await centreOf(page, "Volume down");

  await cdp.send("Input.dispatchTouchEvent", {
    type: "touchStart",
    touchPoints: [
      { ...volumeUp, id: 0 },
      { ...volume_down, id: 1 },
    ],
  });
  await cdp.send("Input.dispatchTouchEvent", { type: "touchEnd", touchPoints: [] });

  await expect.poll(() => lifts(page)).toEqual(["touch pointerup", "touch pointerup"]);
  await expect
    .poll(async () => (await presses(page)).map((c) => c.args as { componentId: string }).map((a) => a.componentId).sort())
    .toEqual(["volume_down", "volume_up"]);
  for (const press of await presses(page)) {
    expect(press.args).toMatchObject({ viewKey: "root/world", touch: true });
  }
  await page.waitForTimeout(300);
  expect(await presses(page)).toHaveLength(2);
});

/** One finger down and up at `at`. */
async function tap(cdp: CDPSession, at: { x: number; y: number }): Promise<void> {
  await cdp.send("Input.dispatchTouchEvent", { type: "touchStart", touchPoints: [{ ...at, id: 0 }] });
  await cdp.send("Input.dispatchTouchEvent", { type: "touchEnd", touchPoints: [] });
}

/** Quit in the sidebar, outside the dialog. */
const sidebarQuit = (page: Page) => page.getByRole("complementary", { name: "Sidebar" }).getByRole("button", { name: "Quit" });

test("a finger on Quit opens the dialog and its lift does not answer it", async ({ page }) => {
  await page.goto("/");
  await expect(sidebarQuit(page)).toBeVisible();
  const cdp = await touchScreen(page);
  await recordLifts(page);

  await tap(cdp, await middleOf(sidebarQuit(page)));

  const dialog = page.getByRole("alertdialog", { name: "Quit Plinth?" });
  await expect(dialog).toBeVisible();
  await expect.poll(() => lifts(page)).toEqual(["touch pointerup"]);
  // The lift, and the click the browser sends after a tap, have long gone by: still open, nothing sent.
  await page.waitForTimeout(500);
  await expect(dialog).toBeVisible();
  expect(await presses(page)).toEqual([]);
});

test("a finger answers the dialog", async ({ page }) => {
  await page.goto("/");
  await expect(sidebarQuit(page)).toBeVisible();
  const cdp = await touchScreen(page);
  const dialog = page.getByRole("alertdialog", { name: "Quit Plinth?" });

  await tap(cdp, await middleOf(sidebarQuit(page)));
  await expect(dialog).toBeVisible();
  // It takes no answer for the time of a double tap.
  await page.waitForTimeout(360);
  await tap(cdp, await middleOf(dialog.getByRole("button", { name: "Cancel" })));

  await expect(dialog).toHaveCount(0);
  await page.waitForTimeout(300);
  expect(await presses(page)).toEqual([]);

  await tap(cdp, await middleOf(sidebarQuit(page)));
  await expect(dialog).toBeVisible();
  // It takes no answer for the time of a double tap.
  await page.waitForTimeout(360);
  await tap(cdp, await middleOf(dialog.getByRole("button", { name: "Quit" })));

  await expect
    .poll(() => presses(page))
    .toEqual([{ cmd: "press", args: { componentId: "quit", viewKey: "root/world", touch: true, confirmed: true } }]);
  await expect(dialog).toHaveCount(0);
});

/** How long the question takes no answer: the time of a double tap. */
const DEAF_MS = 300;

test("two quick taps of a finger on a Quit in the middle leave the question open", async ({ page }) => {
  await installFakeBackend(page, { pages: [[app("bye", "Leave", "quit", 0, 0)]] });
  await openWithTheClockStopped(page);
  const bye = page.getByRole("button", { name: "Leave" });
  await expect(bye).toBeVisible();
  const cdp = await touchScreen(page);
  const dialog = page.getByRole("alertdialog", { name: "Quit Plinth?" });
  await tap(cdp, await middleOf(bye));
  const quit = await middleOf(dialog.getByRole("button", { name: "Quit" }));
  await page.clock.runFor(DEAF_MS);
  await tap(cdp, await middleOf(dialog.getByRole("button", { name: "Cancel" })));
  await expect(dialog).toHaveCount(0);

  await tap(cdp, quit);
  await expect(dialog).toBeVisible();
  await page.clock.runFor(DEAF_MS - 1);
  await tap(cdp, quit);
  await expect(dialog).toBeVisible();
  await page.clock.runFor(500);
  await expect(dialog, "the second one is not kept for later").toBeVisible();
  expect(await presses(page)).toEqual([]);
});

test("a finger held on a repeat button sends while held", async ({ page }) => {
  await installFakeBackend(page, REPEAT_TEMPLATE);
  await page.goto("/");
  const zoom = page.getByRole("button", { name: "Zoom" });
  await expect(zoom).toBeVisible();
  const cdp = await touchScreen(page);
  await recordLifts(page);
  const at = await middleOf(zoom);
  const sent = async () =>
    (await calls(page)).filter((c) => ["press", "release_press", "touch_ended"].includes(c.cmd));
  const down = { cmd: "press", args: { componentId: "zoom", viewKey: "root/world", touch: true, gesture: "down" } };
  const release = { cmd: "release_press", args: { componentId: "zoom" } };
  const touchEnded = { cmd: "touch_ended", args: {} };

  // The finger going down starts it, and it runs while the finger stays.
  await cdp.send("Input.dispatchTouchEvent", { type: "touchStart", touchPoints: [{ ...at, id: 0 }] });
  await expect.poll(sent).toEqual([down]);
  await expect(zoom).toHaveAttribute("data-active", "loop");
  await page.waitForTimeout(500);
  await expect(zoom).toHaveAttribute("data-active", "loop");
  expect(await sent()).toEqual([down]);

  // The lift stops it, and is no tap; the end of the touch follows.
  await cdp.send("Input.dispatchTouchEvent", { type: "touchEnd", touchPoints: [] });
  await expect.poll(() => lifts(page)).toEqual(["touch pointerup"]);
  await expect.poll(sent).toEqual([down, release, touchEnded]);
  await expect(zoom).not.toHaveAttribute("data-active");

  // A finger that slides off the button, straight down onto an empty cell, stops it while
  // still down: the browser takes it to pan, and cancels it.
  const b = await box(zoom);
  await cdp.send("Input.dispatchTouchEvent", { type: "touchStart", touchPoints: [{ ...at, id: 1 }] });
  await expect(zoom).toHaveAttribute("data-active", "loop");
  await cdp.send("Input.dispatchTouchEvent", {
    type: "touchMove",
    touchPoints: [{ x: at.x, y: b.y + b.height * 1.5, id: 1 }],
  });
  await expect.poll(sent).toEqual([down, release, touchEnded, down, release]);
  await expect(zoom).not.toHaveAttribute("data-active");
  await cdp.send("Input.dispatchTouchEvent", { type: "touchEnd", touchPoints: [] });
  await expect.poll(sent).toEqual([down, release, touchEnded, down, release, touchEnded]);
  expect(await lifts(page)).toEqual(["touch pointerup", "touch pointercancel"]);
  await expect(page.getByRole("button", { name: "Volume up" })).toBeVisible();
});

/** Enshrouded in use with `niebla/`, `REPEAT_TEMPLATE`, on the panel, and `raid` to pick; the user's own is `Night Shift`. */
const IN_ENSHROUDED: FakeOptions = {
  ...REPEAT_TEMPLATE,
  templates: {
    active: { key: "niebla/", label: "niebla/" },
    app: "Enshrouded",
    waiting: { key: "builtin:desktop/", label: "Night Shift" },
    user: [
      { key: "niebla/", label: "niebla/", shows: REPEAT_TEMPLATE },
      { key: "raid.yaml", label: "raid", shows: { pages: [[game("ready", "Ready check", 0, 0)]] } },
    ],
  },
  applications: {
    // Two with the same template: from one to the other only the question goes.
    saved: [
      { program: "enshrouded.exe", name: "Enshrouded", template: "niebla/" },
      { program: "notepad.exe", name: "Notepad", template: "niebla/" },
    ],
    inUse: "enshrouded.exe",
  },
};

/** The question of whether to change to `raid`. */
const question = (page: Page) => page.getByRole("alertdialog", { name: "Change to `raid`?", exact: true });

/** Opens the panel in Enshrouded and waits until it hears of the questions. */
async function openPanel(page: Page): Promise<CDPSession> {
  await installFakeBackend(page, IN_ENSHROUDED);
  await page.goto("/");
  await expect(page.getByRole("button", { name: "Volume up" })).toBeVisible();
  await expect
    .poll(async () => (await calls(page)).filter((c) => c.cmd === "plugin:event|listen").map((c) => (c.args as { event: string }).event))
    .toContain("template-question");
  const cdp = await touchScreen(page);
  await recordLifts(page);
  return cdp;
}

/** Picks `raid` in the tray, and waits for the panel to ask. */
async function pickRaid(page: Page): Promise<void> {
  await emitTemplatePicked(page, "raid.yaml");
  await expect(question(page)).toBeVisible();
}

const answers = async (page: Page) =>
  (await calls(page)).filter((c) => c.cmd === "answer_template_question").map((c) => c.args);

test("a finger answers the question about the template, and outside it keeps the one there is", async ({ page }) => {
  const cdp = await openPanel(page);
  const volumeUp = page.getByRole("button", { name: "Volume up" });
  const corner = await box(volumeUp);

  await pickRaid(page);
  await tap(cdp, await middleOf(question(page).getByRole("button", { name: "Keep `niebla/`", exact: true })));
  await expect(question(page)).toHaveCount(0);
  await expect.poll(() => answers(page)).toEqual([{ id: 1, change: false }]);
  await expect(volumeUp).toBeVisible();

  await pickRaid(page);
  await tap(cdp, { x: corner.x + 5, y: corner.y + 5 });
  await expect(question(page)).toHaveCount(0);
  await expect.poll(() => answers(page)).toEqual([{ id: 1, change: false }, { id: 2, change: false }]);
  await expect(volumeUp).toBeVisible();

  await pickRaid(page);
  await tap(cdp, await middleOf(question(page).getByRole("button", { name: "Change", exact: true })));
  await expect(page.getByRole("button", { name: "Ready check" })).toBeVisible();
  await expect(question(page)).toHaveCount(0);
  expect(await answers(page)).toEqual([
    { id: 1, change: false },
    { id: 2, change: false },
    { id: 3, change: true },
  ]);
  // None of the three taps pressed what was under the dialog.
  await page.waitForTimeout(300);
  expect(await presses(page)).toEqual([]);
});

for (const where of ["Keep", "Change", "the outside"] as const) {
  test(`a finger that was down before the question does not answer it when it lifts: over ${where}`, async ({ page }) => {
    const cdp = await openPanel(page);
    // Where that part of the dialog will be: seen once, and taken away.
    await pickRaid(page);
    const corner = await box(page.locator(".page-surface"));
    const at =
      where === "the outside"
        ? { x: corner.x + 5, y: corner.y + 5 }
        : await middleOf(question(page).getByRole("button", { name: where === "Keep" ? "Keep `niebla/`" : "Change", exact: true }));
    await emitInUse(page, "notepad.exe");
    await expect(question(page)).toHaveCount(0);

    await cdp.send("Input.dispatchTouchEvent", { type: "touchStart", touchPoints: [{ ...at, id: 0 }] });
    await pickRaid(page);
    await cdp.send("Input.dispatchTouchEvent", { type: "touchEnd", touchPoints: [] });
    await expect.poll(() => lifts(page)).toEqual(["touch pointerup"]);
    // The lift, and the click the browser sends after a tap, have long gone by.
    await page.waitForTimeout(500);
    await expect(question(page)).toBeVisible();
    expect(await answers(page)).toEqual([]);

    // The next touch does answer.
    await tap(cdp, at);
    await expect.poll(() => answers(page)).toEqual([{ id: 2, change: where === "Change" }]);
  });
}

test("a repeat goes on under the question while the finger stays on its button", async ({ page }) => {
  const cdp = await openPanel(page);
  const zoom = page.getByRole("button", { name: "Zoom" });
  const at = await middleOf(zoom);
  const releases = async () => (await calls(page)).filter((c) => c.cmd === "release_press");

  await cdp.send("Input.dispatchTouchEvent", { type: "touchStart", touchPoints: [{ ...at, id: 0 }] });
  await expect(zoom).toHaveAttribute("data-active", "loop");
  await pickRaid(page);
  // A finger is never quite still.
  await cdp.send("Input.dispatchTouchEvent", { type: "touchMove", touchPoints: [{ x: at.x + 2, y: at.y + 1, id: 0 }] });
  await page.waitForTimeout(500);
  await expect(zoom).toHaveAttribute("data-active", "loop");
  expect(await releases()).toEqual([]);

  await cdp.send("Input.dispatchTouchEvent", { type: "touchEnd", touchPoints: [] });
  await expect.poll(releases).toEqual([{ cmd: "release_press", args: { componentId: "zoom" } }]);
  await expect(zoom).not.toHaveAttribute("data-active");
  await expect(question(page)).toBeVisible();
  expect(await answers(page)).toEqual([]);
});

test("a question that goes away under a finger is not answered", async ({ page }) => {
  const cdp = await openPanel(page);
  await pickRaid(page);
  const at = await middleOf(question(page).getByRole("button", { name: "Change", exact: true }));
  await cdp.send("Input.dispatchTouchEvent", { type: "touchStart", touchPoints: [{ ...at, id: 0 }] });
  await emitInUse(page, "notepad.exe");
  await expect(question(page)).toHaveCount(0);
  await cdp.send("Input.dispatchTouchEvent", { type: "touchEnd", touchPoints: [] });

  await page.waitForTimeout(500);
  expect(await answers(page)).toEqual([]);
  expect(await presses(page)).toEqual([]);
  await expect(page.getByRole("button", { name: "Volume up" })).toBeVisible();
});
