import { expect, test, type CDPSession, type Locator, type Page } from "@playwright/test";

import { calls, game, installFakeBackend, REPEAT_TEMPLATE } from "./fakeBackend";
import { box } from "./gestures";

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
  await expect(page.getByRole("button", { name: "World map" })).toBeVisible();
  const cdp = await touchScreen(page);
  await recordLifts(page);
  const at = await centreOf(page, "World map");

  await cdp.send("Input.dispatchTouchEvent", { type: "touchStart", touchPoints: [{ ...at, id: 0 }] });
  await page.waitForTimeout(1500);
  // Held: nothing has pressed yet.
  expect(await presses(page)).toEqual([]);
  await cdp.send("Input.dispatchTouchEvent", { type: "touchEnd", touchPoints: [] });

  // The finger lifted, it was not cancelled.
  await expect.poll(() => lifts(page)).toEqual(["touch pointerup"]);
  await expect
    .poll(() => presses(page))
    .toEqual([{ cmd: "press", args: { componentId: "world_map", viewKey: "root/world", touch: true } }]);
  // The view is the one that press answered with: the same page, and no error.
  await expect(page.getByRole("button", { name: "World map" })).toBeVisible();
  await expect(page.getByRole("alert")).toHaveCount(0);
  expect((await calls(page)).filter((c) => c.cmd === "navigate")).toEqual([]);
  // Nothing more arrives after the lift.
  await page.waitForTimeout(300);
  expect(await presses(page)).toHaveLength(1);
});

test("a finger held on a button fires its long press", async ({ page }) => {
  await installFakeBackend(page, {
    pages: [[{ ...game("world_map", "World map", 0, 0), longPress: { enabled: true } }, game("character", "Character", 0, 1)]],
    pageIds: ["world"],
  });
  await page.goto("/");
  await expect(page.getByRole("button", { name: "World map" })).toBeVisible();
  const cdp = await touchScreen(page);
  await recordLifts(page);
  const at = await centreOf(page, "World map");

  await cdp.send("Input.dispatchTouchEvent", { type: "touchStart", touchPoints: [{ ...at, id: 0 }] });
  // Held past the 400 ms: the long press goes out with the finger still down.
  await expect
    .poll(() => presses(page))
    .toEqual([{ cmd: "press", args: { componentId: "world_map", viewKey: "root/world", touch: true, gesture: "longPress" } }]);
  await page.waitForTimeout(300);
  await cdp.send("Input.dispatchTouchEvent", { type: "touchEnd", touchPoints: [] });

  // The finger lifted, it was not cancelled, and the lift is no tap.
  await expect.poll(() => lifts(page)).toEqual(["touch pointerup"]);
  await page.waitForTimeout(300);
  expect(await presses(page)).toHaveLength(1);
});

test("two finger taps fire the double tap", async ({ page }) => {
  await installFakeBackend(page, {
    pages: [[{ ...game("world_map", "World map", 0, 0), doubleTap: { enabled: true } }, game("character", "Character", 0, 1)]],
    pageIds: ["world"],
  });
  await page.goto("/");
  await expect(page.getByRole("button", { name: "World map" })).toBeVisible();
  const cdp = await touchScreen(page);
  await recordLifts(page);
  const at = await centreOf(page, "World map");

  for (let i = 0; i < 2; i++) {
    await cdp.send("Input.dispatchTouchEvent", { type: "touchStart", touchPoints: [{ ...at, id: 0 }] });
    await cdp.send("Input.dispatchTouchEvent", { type: "touchEnd", touchPoints: [] });
  }

  // Both fingers lifted, none was cancelled, and the two are one double tap.
  await expect.poll(() => lifts(page)).toEqual(["touch pointerup", "touch pointerup"]);
  await expect
    .poll(() => presses(page))
    .toEqual([{ cmd: "press", args: { componentId: "world_map", viewKey: "root/world", touch: true, gesture: "doubleTap" } }]);
  // No tap comes after the window.
  await page.waitForTimeout(500);
  expect(await presses(page)).toHaveLength(1);
});

test("two fingers on two buttons press both", async ({ page }) => {
  await page.goto("/");
  await expect(page.getByRole("button", { name: "World map" })).toBeVisible();
  const cdp = await touchScreen(page);
  await recordLifts(page);
  const worldMap = await centreOf(page, "World map");
  const character = await centreOf(page, "Character");

  await cdp.send("Input.dispatchTouchEvent", {
    type: "touchStart",
    touchPoints: [
      { ...worldMap, id: 0 },
      { ...character, id: 1 },
    ],
  });
  await cdp.send("Input.dispatchTouchEvent", { type: "touchEnd", touchPoints: [] });

  await expect.poll(() => lifts(page)).toEqual(["touch pointerup", "touch pointerup"]);
  await expect
    .poll(async () => (await presses(page)).map((c) => c.args as { componentId: string }).map((a) => a.componentId).sort())
    .toEqual(["character", "world_map"]);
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
  await tap(cdp, await middleOf(dialog.getByRole("button", { name: "Cancel" })));

  await expect(dialog).toHaveCount(0);
  await page.waitForTimeout(300);
  expect(await presses(page)).toEqual([]);

  await tap(cdp, await middleOf(sidebarQuit(page)));
  await expect(dialog).toBeVisible();
  await tap(cdp, await middleOf(dialog.getByRole("button", { name: "Quit" })));

  await expect
    .poll(() => presses(page))
    .toEqual([{ cmd: "press", args: { componentId: "quit", viewKey: "root/world", touch: true } }]);
  await expect(dialog).toHaveCount(0);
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
  await expect(page.getByRole("button", { name: "World map" })).toBeVisible();
});
