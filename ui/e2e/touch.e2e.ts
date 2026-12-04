import { expect, test, type CDPSession, type Page } from "@playwright/test";

import { calls, installFakeBackend } from "./fakeBackend";
import { box } from "./gestures";

// A touch screen, as the panel's on Windows.
test.use({ hasTouch: true });

/** The centre of the button named `name`. */
async function centreOf(page: Page, name: string) {
  const b = await box(page.getByRole("button", { name }));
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
