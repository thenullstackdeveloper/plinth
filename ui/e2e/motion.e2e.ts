import { expect, type Locator, type Page, test } from "@playwright/test";

import type { Effects, MotionMode } from "../src/adapters/panelApi";
import defaultTheme from "../src/testing/fixtures/themes/default.json" with { type: "json" };
import { app, emitPanelChanged, game, hasQuit, installFakeBackend } from "./fakeBackend";
import { type Frame, pageChange, readFrames, startFrames } from "./frames";
import { blankPoint, box, swipe } from "./gestures";

/** `pageTransitionMs` the fake backend sends: `motion.page-transition.duration` of the default theme. */
const TRANSITION_MS = 200;
/** Two frames at 60 Hz, in whole milliseconds. */
const MARGIN_MS = 34;
const SWIPE_LEFT = -400;
const SWIPE_RIGHT = 400;
/** How far the elastic drag lets the surface go at an edge (`dragElastic` 0.2 of 400 px), plus 2 px. */
const EDGE_REACH_PX = 82;
/** From this long after the `pointerup` on, the refused surface is back at rest. */
const BACK_BY_MS = 300;
/** How long the recording runs after a refused swipe. */
const RECORD_MS = 700;

test("a page change lasts motion.page-transition.duration", async ({ page }) => {
  await installFakeBackend(page);
  await page.goto("/");
  await expect(page.getByRole("button", { name: "Volume up" })).toBeVisible();

  const from = await blankPoint(page);
  await startFrames(page);
  await swipe(page, from, SWIPE_LEFT);
  await expect(page.getByRole("button", { name: "Browser" })).toBeVisible();
  await page.waitForTimeout(300);

  const { upAt, frames } = await readFrames(page);
  // From the first frame the slides move to the first one the new page is
  // still: the backend call and React's render before it are not the animation.
  const { start, settled } = pageChange(frames, upAt);
  expect(settled - start).toBeLessThanOrEqual(TRANSITION_MS + MARGIN_MS);
});

test("while the page changes, the leaving page never covers the sidebar", async ({ page }) => {
  await installFakeBackend(page, { sidebarSide: "left" });
  await page.goto("/");
  await expect(page.getByRole("button", { name: "Volume up" })).toBeVisible();

  // The sidebar's bottom-left corner, the farthest point from the page.
  const aside = await box(page.getByRole("complementary", { name: "Sidebar" }));
  const probe = { x: aside.x + 4, y: aside.y + aside.height - 4 };
  const from = await blankPoint(page);
  await startFrames(page, probe);
  await swipe(page, from, SWIPE_LEFT);
  await expect(page.getByRole("button", { name: "Browser" })).toBeVisible();
  await page.waitForTimeout(300);

  const { frames } = await readFrames(page);
  expect(frames.map((f) => f.probeHit).filter((hit) => hit !== "sidebar")).toEqual([]);
  // Both pages on screen at once: the test did see the change of page.
  expect(frames.some((f) => f.slides.length === 2)).toBe(true);
});

/**
 * Swipes `dx` from a blank point, against an edge the backend refuses, and
 * returns the frames from the `pointerup` on, after checking there are enough
 * from `BACK_BY_MS` on that the at-rest condition cannot pass without data.
 */
async function refusedSwipe(page: Page, dx: number) {
  const from = await blankPoint(page);
  await startFrames(page);
  await swipe(page, from, dx);
  await page.waitForTimeout(RECORD_MS);
  const { upAt, frames } = await readFrames(page);
  const after = frames.filter((f) => f.t >= upAt);
  const late = after.filter((f) => f.t >= upAt + BACK_BY_MS);
  expect(late.length).toBeGreaterThanOrEqual(10);
  return { after, late };
}

const surface = (f: Frame) => f.surfaces[0];

// Both conditions are soft, so a failure reports each one that does not hold.

test("a swipe refused at the first page springs back without going further", async ({ page }) => {
  await installFakeBackend(page);
  await page.goto("/");
  await expect(page.getByRole("button", { name: "Volume up" })).toBeVisible();

  const { after, late } = await refusedSwipe(page, SWIPE_RIGHT);
  // No further than where the finger let go: no momentum past the elastic reach.
  expect.soft(Math.max(...after.map(surface))).toBeLessThanOrEqual(EDGE_REACH_PX);
  // Back at rest, and staying there, by BACK_BY_MS after the pointerup.
  expect.soft(Math.max(...late.map((f) => Math.abs(surface(f))))).toBeLessThanOrEqual(0.5);
  await expect(page.getByRole("button", { name: "Volume up" })).toBeVisible();
});

test("a swipe refused at the last page springs back without going further", async ({ page }) => {
  await installFakeBackend(page);
  await page.goto("/");
  await expect(page.getByRole("button", { name: "Volume up" })).toBeVisible();
  await swipe(page, await blankPoint(page), SWIPE_LEFT);
  await expect(page.getByRole("button", { name: "Browser" })).toBeVisible();
  // Let the change of page end before the next swipe grabs the new surface.
  await page.waitForTimeout(500);
  await swipe(page, await blankPoint(page), SWIPE_LEFT);
  await expect(page.getByRole("button", { name: "Games" })).toBeVisible();
  await page.waitForTimeout(500);

  const { after, late } = await refusedSwipe(page, SWIPE_LEFT);
  expect.soft(Math.min(...after.map(surface))).toBeGreaterThanOrEqual(-EDGE_REACH_PX);
  expect.soft(Math.max(...late.map((f) => Math.abs(surface(f))))).toBeLessThanOrEqual(0.5);
  await expect(page.getByRole("button", { name: "Games" })).toBeVisible();
});

// --- The effects of the catalogue ---

/**
 * Opens the panel under `effects`, and the user's `motion` when given, and
 * swipes from page 1 to page 2, recording every frame; returns them once
 * page 2 is shown and its change has had time to end.
 */
async function changePage(page: Page, effects: Partial<Effects>, motion?: MotionMode) {
  await installFakeBackend(page, { effects, motion });
  await page.goto("/");
  await expect(page.getByRole("button", { name: "Volume up" })).toBeVisible();

  const from = await blankPoint(page);
  await startFrames(page);
  await swipe(page, from, SWIPE_LEFT);
  await expect(page.getByRole("button", { name: "Browser" })).toBeVisible();
  await page.waitForTimeout(300);
  return readFrames(page);
}

/** Whether frame `f` shows the button labelled `label` on a page. */
const shows = (f: Frame, label: string) => f.labels.includes(label);

test("fade does not move the page", async ({ page }) => {
  const { upAt, frames } = await changePage(page, { pageTransition: "fade" });
  const after = frames.filter((f) => f.t >= upAt);

  // The test did see the change: both pages on screen at once…
  expect(after.some((f) => shows(f, "Volume up") && shows(f, "Browser"))).toBe(true);
  // …neither of them ever off the page's edge…
  expect(frames.flatMap((f) => f.slides.map((s) => s.dx)).filter((dx) => Math.abs(dx) > 0.5)).toEqual([]);
  // …while the opacity changes: a page half seen on some frame.
  expect(after.some((f) => f.slides.some((s) => s.opacity > 0 && s.opacity < 1))).toBe(true);
});

test("with reduced motion a page change only fades", async ({ page }) => {
  // The system's "reduce motion", which the template's `slide` gives way to
  // when the user chose to follow it.
  await page.emulateMedia({ reducedMotion: "reduce" });
  const { upAt, frames } = await changePage(page, {}, "system");
  const after = frames.filter((f) => f.t >= upAt);

  // The test did see the change: both pages on screen at once…
  expect(after.some((f) => shows(f, "Volume up") && shows(f, "Browser"))).toBe(true);
  // …neither of them ever off the page's edge, nor at another size…
  expect(frames.flatMap((f) => f.slides.map((s) => s.dx)).filter((dx) => Math.abs(dx) > 0.5)).toEqual([]);
  expect(frames.flatMap((f) => f.slides.map((s) => s.scale)).filter((scale) => scale !== 1)).toEqual([]);
  // …while the opacity changes: a page half seen on some frame.
  expect(after.some((f) => f.slides.some((s) => s.opacity > 0 && s.opacity < 1))).toBe(true);
});

test("always animate slides even with reduced motion", async ({ page }) => {
  // The system asks for less motion; the user's choice, the default, wins.
  await page.emulateMedia({ reducedMotion: "reduce" });
  const { frames } = await changePage(page, {});

  expect(frames.flatMap((f) => f.slides.map((s) => s.dx)).some((dx) => Math.abs(dx) > 0.5)).toBe(true);
});

test("reduce motion fades even when the system animates", async ({ page }) => {
  // No "reduce motion" from the system: the user's choice alone fades.
  const { upAt, frames } = await changePage(page, {}, "reduced");
  const after = frames.filter((f) => f.t >= upAt);

  // The test did see the change: both pages on screen at once…
  expect(after.some((f) => shows(f, "Volume up") && shows(f, "Browser"))).toBe(true);
  // …neither of them ever off the page's edge, nor at another size…
  expect(frames.flatMap((f) => f.slides.map((s) => s.dx)).filter((dx) => Math.abs(dx) > 0.5)).toEqual([]);
  expect(frames.flatMap((f) => f.slides.map((s) => s.scale)).filter((scale) => scale !== 1)).toEqual([]);
  // …while the opacity changes: a page half seen on some frame.
  expect(after.some((f) => f.slides.some((s) => s.opacity > 0 && s.opacity < 1))).toBe(true);
});

test("none changes page with no frame in between", async ({ page }) => {
  const { upAt, frames } = await changePage(page, { pageTransition: "none" });
  const after = frames.filter((f) => f.t >= upAt);

  // The first frame with page 2 has it alone, in place and opaque…
  const first = after.find((f) => shows(f, "Browser"));
  expect(first, "a frame shows page 2").toBeDefined();
  expect(first?.slides).toHaveLength(1);
  expect(Math.abs(first?.slides[0].dx ?? Number.NaN)).toBeLessThanOrEqual(0.5);
  expect(first?.slides[0].opacity).toBe(1);
  // …and no frame ever shows both pages.
  expect(frames.filter((f) => shows(f, "Volume up") && shows(f, "Browser"))).toEqual([]);
  // Page 1 was on screen until then: the recording covers the change.
  expect(frames.some((f) => shows(f, "Volume up"))).toBe(true);
});

/**
 * The frames recorded since `startFrames`, with no `pointerup` needed: a
 * template change comes from the tray, not from a touch.
 */
function recorded(page: Page): Promise<Frame[]> {
  return page.evaluate(() => (window as unknown as { __plinthFrames: { frames: Frame[] } }).__plinthFrames.frames);
}

/** Until the change of page has ended: one `.page-slide` left. */
async function oneSlide(page: Page): Promise<void> {
  await expect(page.locator(".page-slide")).toHaveCount(1);
}

test("a template change never animates, even from another page", async ({ page }) => {
  await installFakeBackend(page);
  await page.goto("/");
  await expect(page.getByRole("button", { name: "Volume up" })).toBeVisible();
  await swipe(page, await blankPoint(page), SWIPE_LEFT);
  await expect(page.getByRole("button", { name: "Browser" })).toBeVisible();
  await oneSlide(page);

  await startFrames(page);
  // A frame before the change: the fake answers at once, so the new template
  // could otherwise be drawn before the recording's first frame.
  await expect.poll(async () => (await recorded(page)).length).toBeGreaterThan(0);
  // The same template again: a new generation, back on page 1.
  await emitPanelChanged(page);
  await expect(page.getByRole("button", { name: "Volume up" })).toBeVisible();
  await page.waitForTimeout(300);

  const frames = await recorded(page);
  // The recording did see the change: Browser first, Volume up at the end.
  expect(frames.some((f) => shows(f, "Browser"))).toBe(true);
  expect(shows(frames[frames.length - 1], "Volume up")).toBe(true);
  // Never two pages at once, and never one off the page's edge.
  expect(frames.filter((f) => f.slides.length > 1)).toEqual([]);
  expect(frames.flatMap((f) => f.slides.map((s) => s.dx)).filter((dx) => Math.abs(dx) > 0.5)).toEqual([]);
});

test("a prev_page button brings the page in from the left", async ({ page }) => {
  await installFakeBackend(page, {
    sidebar: [
      app("lock", "Lock", "toggle_lock", 0),
      app("switch_side", "Switch side", "switch_sidebar", 1),
      app("quit", "Quit", "quit", 2),
      app("prev_page", "Prev", "prev_page", 3),
      app("next_page", "Next", "next_page", 4),
    ],
  });
  await page.goto("/");
  await expect(page.getByRole("button", { name: "Volume up" })).toBeVisible();
  await page.getByRole("button", { name: "Next" }).click();
  await expect(page.getByRole("button", { name: "Browser" })).toBeVisible();
  await oneSlide(page);

  await startFrames(page);
  await page.getByRole("button", { name: "Prev" }).click();
  await expect(page.getByRole("button", { name: "Volume up" })).toBeVisible();
  await page.waitForTimeout(300);

  const { frames } = await readFrames(page);
  const first = frames.find((f) => f.slides.length === 2);
  expect(first, "a frame shows both pages").toBeDefined();
  const entering = first?.slides.find((s) => s.labels.includes("Volume up"));
  expect(entering, "Volume up is one of them").toBeDefined();
  // The page before comes in from the left.
  expect(entering?.dx).toBeLessThan(0);
});

/** The colour Chromium paints behind a button, and its computed `transform`. */
function looksOf(locator: Locator): Promise<{ background: string; transform: string }> {
  return locator.evaluate((el) => {
    const style = getComputedStyle(el);
    return { background: style.backgroundColor, transform: style.transform };
  });
}

/** The horizontal scale of the button's `transform` matrix: 1 without one. */
async function scaleOf(locator: Locator): Promise<number> {
  const { transform } = await looksOf(locator);
  if (transform === "none") return 1;
  const match = /^matrix\(([^,]+),/.exec(transform);
  if (!match) throw new Error(`not a 2D matrix: ${transform}`);
  return Number(match[1]);
}

/** Presses the mouse down on the middle of `locator`, and checks it is held (`:active`). */
async function holdDown(page: Page, locator: Locator): Promise<void> {
  const b = await box(locator);
  await page.mouse.move(b.x + b.width / 2, b.y + b.height / 2);
  await page.mouse.down();
  expect(await locator.evaluate((el) => el.matches(":active"))).toBe(true);
}

/** Longer than `motion.press-feedback.duration` (80 ms in the default theme): any feedback has run by then. */
const FEEDBACK_RUN_MS = 250;

test("sink scales the pressed button", async ({ page }) => {
  await installFakeBackend(page, { effects: { press: "sink" } });
  await page.goto("/");
  const volumeUp = page.getByRole("button", { name: "Volume up" });
  await expect(volumeUp).toBeVisible();
  const rest = await looksOf(volumeUp);
  expect(rest.transform).toBe("none");

  await holdDown(page, volumeUp);
  // Shrunk to 0.96 while held…
  await expect.poll(async () => Math.abs((await scaleOf(volumeUp)) - 0.96)).toBeLessThanOrEqual(0.01);
  // …in its colour at rest, not `color.button.background.pressed`.
  expect((await looksOf(volumeUp)).background).toBe(rest.background);
  await page.mouse.up();
  await expect.poll(() => scaleOf(volumeUp)).toBe(1);
});

test("with reduced motion a sink press does not shrink", async ({ page }) => {
  // The system's "reduce motion", followed because the user chose to.
  await page.emulateMedia({ reducedMotion: "reduce" });
  await installFakeBackend(page, { effects: { press: "sink" }, motion: "system" });
  await page.goto("/");
  const volumeUp = page.getByRole("button", { name: "Volume up" });
  await expect(volumeUp).toBeVisible();
  const rest = await looksOf(volumeUp);

  await holdDown(page, volumeUp);
  await page.waitForTimeout(FEEDBACK_RUN_MS);
  // Held, and at its size: `sink` still keeps the colour at rest, with no scale.
  expect(await scaleOf(volumeUp)).toBe(1);
  expect((await looksOf(volumeUp)).background).toBe(rest.background);
  await page.mouse.up();
});

test("always animate sinks a key even with reduced motion", async ({ page }) => {
  // The system asks for less motion; the user's choice, the default, wins.
  await page.emulateMedia({ reducedMotion: "reduce" });
  await installFakeBackend(page, { effects: { press: "sink" } });
  await page.goto("/");
  const volumeUp = page.getByRole("button", { name: "Volume up" });
  await expect(volumeUp).toBeVisible();

  await holdDown(page, volumeUp);
  await expect.poll(() => scaleOf(volumeUp)).toBeLessThan(1);
  await page.mouse.up();
});

test("reduce motion does not sink a key even when the system animates", async ({ page }) => {
  // No "reduce motion" from the system: the user's choice alone keeps the size.
  await installFakeBackend(page, { effects: { press: "sink" }, motion: "reduced" });
  await page.goto("/");
  const volumeUp = page.getByRole("button", { name: "Volume up" });
  await expect(volumeUp).toBeVisible();
  const rest = await looksOf(volumeUp);

  await holdDown(page, volumeUp);
  await page.waitForTimeout(FEEDBACK_RUN_MS);
  expect(await scaleOf(volumeUp)).toBe(1);
  expect((await looksOf(volumeUp)).background).toBe(rest.background);
  await page.mouse.up();
});

test("press none gives no visual feedback", async ({ page }) => {
  await installFakeBackend(page, { effects: { press: "none" } });
  await page.goto("/");
  const volumeUp = page.getByRole("button", { name: "Volume up" });
  await expect(volumeUp).toBeVisible();
  const rest = await looksOf(volumeUp);

  await holdDown(page, volumeUp);
  await page.waitForTimeout(FEEDBACK_RUN_MS);
  expect(await looksOf(volumeUp)).toEqual(rest);
  await page.mouse.up();
});

test("quit_has_the_press_effect_of_the_others", async ({ context }) => {
  // Its own colour while it is touched is another red: before, it did not change with any of the three.
  const [rest, pressed] = ["background-rest", "background-pressed"].map((name) =>
    hexToRgb(defaultTheme.quit[`--plinth-color-button-${name}` as keyof typeof defaultTheme.quit]),
  );
  expect(pressed).not.toBe(rest);
  const inPage = { ...app("bye", "Bye", "quit", 0, 1) };
  for (const [press, background, scale] of [
    ["lighten", pressed, 1],
    ["sink", rest, 0.96],
    ["none", rest, 1],
  ] as const) {
    const page = await context.newPage();
    await installFakeBackend(page, { effects: { press }, pages: [[game("volume_up", "Volume up", 0, 0), inPage]] });
    await page.goto("/");
    for (const name of ["Quit", "Bye"]) {
      const quit = page.getByRole("button", { name });
      expect((await looksOf(quit)).background, `${press}, ${name}`).toBe(rest);
      await holdDown(page, quit);
      await page.waitForTimeout(FEEDBACK_RUN_MS);
      expect((await looksOf(quit)).background, `${press}, ${name}`).toBe(background);
      expect(await scaleOf(quit), `${press}, ${name}`).toBeCloseTo(scale, 2);
      // As one of its neighbours does.
      await page.mouse.move(0, 0);
      await page.mouse.up();
      await expect.poll(async () => (await looksOf(quit)).background).toBe(rest);
    }
    const other = page.getByRole("button", { name: "Volume up" });
    const before = await looksOf(other);
    await holdDown(page, other);
    await page.waitForTimeout(FEEDBACK_RUN_MS);
    expect((await looksOf(other)).background !== before.background, press).toBe(press === "lighten");
    expect(await scaleOf(other), press).toBeCloseTo(scale, 2);
    await page.mouse.move(0, 0);
    await page.mouse.up();
    expect(await hasQuit(page)).toEqual([]);
    await page.close();
  }
});

test("locked, quit has no press effect and the lock keeps its colour", async ({ context }) => {
  const quitBackground = hexToRgb(defaultTheme.vars["--plinth-color-quit-background"]);
  const toggledBackground = hexToRgb(defaultTheme.vars["--plinth-color-button-background-toggled"]);
  for (const press of ["lighten", "sink", "none"] as const) {
    const page = await context.newPage();
    await installFakeBackend(page, { effects: { press } });
    await page.goto("/");
    const quit = page.getByRole("button", { name: "Quit" });
    const lock = page.getByRole("button", { name: "Lock" });
    await lock.click();
    await expect(lock).toHaveAttribute("aria-pressed", "true");

    // Dimmed while locked, a press does nothing and nothing is seen of it…
    await expect(quit).toHaveAttribute("aria-disabled", "true");
    await holdDown(page, quit);
    await page.waitForTimeout(FEEDBACK_RUN_MS);
    expect(await looksOf(quit), press).toEqual({ background: quitBackground, transform: "none" });
    await page.mouse.move(0, 0);
    await page.mouse.up();

    // …and the lock, on and held down, keeps its toggled colour.
    await holdDown(page, lock);
    await page.waitForTimeout(FEEDBACK_RUN_MS);
    expect((await looksOf(lock)).background, press).toBe(toggledBackground);
    await page.mouse.move(0, 0);
    await page.mouse.up();
    await page.close();
  }
});

/** `#rrggbb` as Chromium writes a computed colour. */
function hexToRgb(hex: string): string {
  const [r, g, b] = [1, 3, 5].map((i) => Number.parseInt(hex.slice(i, i + 2), 16));
  return `rgb(${r}, ${g}, ${b})`;
}
