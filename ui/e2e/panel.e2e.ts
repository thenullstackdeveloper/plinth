import { expect, test, type Locator, type Page } from "@playwright/test";

import type { ComponentDto, PageDto, ThemeVars } from "../src/adapters/panelApi";
import bundledInLanguages from "../src/testing/fixtures/bundled/in-languages.json" with { type: "json" };
import referenceInLanguages from "../src/testing/fixtures/reference/in-languages.json" with { type: "json" };
import defaultTheme from "../src/testing/fixtures/themes/default.json" with { type: "json" };
import maxTheme from "../src/testing/fixtures/max-theme.json" with { type: "json" };
import sliceTheme from "../src/testing/fixtures/slice-theme.json" with { type: "json" };
import {
  app,
  calls,
  emitInUse,
  emitPanelChanged,
  emitTemplateError,
  emitTemplatePicked,
  type FakeOptions,
  type FakeTemplate,
  game,
  HOLD_TEMPLATE,
  installFakeBackend,
  LAUNCH_TEMPLATE,
  launched,
  LOCK_RULES_TEMPLATE,
  LOOP_TEMPLATE,
  REPEAT_TEMPLATE,
  spanning,
  TEN_LANGUAGES,
  viewKey,
} from "./fakeBackend";
import { asRead } from "../src/testing/saying";
import { CATALOGUES } from "../src/texts";
import type { UiLanguage } from "../src/texts/languages";
import { blankPoint, box, swipe } from "./gestures";

const SWIPE_LEFT = -400;

test.beforeEach(async ({ page }) => {
  await installFakeBackend(page);
});

test("the draggable surface covers the whole page, which fills the window's height", async ({ page }) => {
  await page.goto("/");
  await expect(page.getByRole("button", { name: "Volume up" })).toBeVisible();

  const area = await box(page.getByRole("region", { name: "Page" }));
  const surface = await box(page.locator(".page-surface"));
  const viewport = page.viewportSize()!;
  expect(area.height).toBe(viewport.height);
  expect(surface).toEqual(area);

  const blank = await blankPoint(page);
  const hit = await page.evaluate(({ x, y }) => {
    const el = document.elementFromPoint(x, y);
    return { surface: el?.closest(".page-surface") !== null, button: el?.closest("button") !== null };
  }, blank);
  // On the surface, and on no button: a swipe from there starts on the surface itself.
  expect(hit).toEqual({ surface: true, button: false });
});

/** Where `part` of the text of `locator` is drawn, from the left of the window. */
const leftOf = (locator: Locator, part: string): Promise<number> =>
  locator.evaluate((element, part) => {
    const text = element.firstChild as Text;
    const from = text.data.indexOf(part);
    const range = document.createRange();
    range.setStart(text, from);
    range.setEnd(text, from + part.length);
    return range.getBoundingClientRect().left;
  }, part);

test("a text in Hebrew is read from right to left in its button, and one in English as always", async ({ page }) => {
  await installFakeBackend(page, {
    pages: [
      [
        { ...game("jump", "קפיצה 2", 0, 0), sublabel: "2 קפיצות" },
        { ...game("run", "Run 2", 0, 1), sublabel: "2 runs" },
      ],
    ],
    templateLanguage: "he",
  });
  await page.goto("/");
  const texts = (name: string) => {
    const button = page.getByRole("button", { name, exact: true });
    return [button.locator(".plinth-button__label"), button.locator(".plinth-button__sublabel")] as const;
  };

  const [label, sublabel] = texts("קפיצה 2");
  await expect(label).toBeVisible();
  await expect(label).toHaveCSS("direction", "rtl");
  await expect(sublabel).toHaveCSS("direction", "rtl");
  // What is written first is at the right: the word of the label, and the number of the line under it.
  expect(await leftOf(label, "קפיצה")).toBeGreaterThan(await leftOf(label, "2"));
  expect(await leftOf(sublabel, "2")).toBeGreaterThan(await leftOf(sublabel, "קפיצות"));

  const [english, under] = texts("Run 2");
  await expect(english).toHaveCSS("direction", "ltr");
  await expect(under).toHaveCSS("direction", "ltr");
  expect(await leftOf(english, "Run")).toBeLessThan(await leftOf(english, "2"));

  // Only the texts turn: the panel is laid out as always.
  await expect(page.locator(".panel")).toHaveCSS("direction", "ltr");
  const [first, second] = [await box(label), await box(english)];
  expect(first.x).toBeLessThan(second.x);
  // And its language is said on the page and on the sidebar, not on the window.
  const languages = await page
    .locator(".plinth-button__label")
    .evaluateAll((all) => [...new Set(all.map((text) => text.closest("[lang]")?.getAttribute("lang")))]);
  expect(languages).toEqual(["he"]);
  await expect(page.locator("html")).toHaveAttribute("lang", "en");
});

test("a hold button stays on until it is tapped again", async ({ page }) => {
  await installFakeBackend(page, HOLD_TEMPLATE);
  await page.goto("/");
  const autorun = page.getByRole("button", { name: "Autorun" });
  const toggled = "rgb(224, 176, 92)";
  await expect(autorun).not.toHaveAttribute("data-active");

  // A tap holds its key: the button stays on, with the glow of the default `effects.hold`.
  await autorun.click();
  await expect(autorun).toHaveAttribute("data-active", "hold");
  await expect(autorun).toHaveCSS("border-top-color", toggled);
  // It stays on, with nothing more sent.
  await page.waitForTimeout(300);
  await expect(autorun).toHaveAttribute("data-active", "hold");

  // The next tap lets it go.
  await autorun.click();
  await expect(autorun).not.toHaveAttribute("data-active");
  await expect(autorun).not.toHaveCSS("border-top-color", toggled);

  // Held again, the lock lets it go.
  await autorun.click();
  await expect(autorun).toHaveAttribute("data-active", "hold");
  await page.getByRole("button", { name: "Lock" }).click();
  await expect(autorun).not.toHaveAttribute("data-active");
  const presses = (await calls(page)).filter((c) => c.cmd === "press").map((c) => c.args);
  expect(presses).toEqual([
    { componentId: "autorun", viewKey: "root/world" },
    { componentId: "autorun", viewKey: "root/world" },
    { componentId: "autorun", viewKey: "root/world" },
    { componentId: "lock", viewKey: "root/world" },
  ]);
});

test("a loop button pulses until it is tapped again", async ({ page }) => {
  await installFakeBackend(page, LOOP_TEMPLATE);
  await page.goto("/");
  const farm = page.getByRole("button", { name: "Farm" });
  const pulse = async () => farm.evaluate((el) => getComputedStyle(el).animationName);
  await expect(farm).not.toHaveAttribute("data-active");
  await expect.poll(pulse).toBe("none");

  // A tap starts the loop: the button beats with the default `effects.loop`, a round every
  // 100 ms but at most twice a second.
  await farm.click();
  await expect(farm).toHaveAttribute("data-active", "loop");
  await expect(farm).toHaveAttribute("data-active-effect", "pulse");
  await expect.poll(pulse).toBe("plinth-loop-pulse");
  await expect(farm).toHaveCSS("animation-duration", "0.5s");
  // It keeps beating, with nothing more sent.
  await page.waitForTimeout(300);
  await expect(farm).toHaveAttribute("data-active", "loop");

  // The next tap stops it.
  await farm.click();
  await expect(farm).not.toHaveAttribute("data-active");
  await expect.poll(pulse).toBe("none");

  // Started again, the lock stops it.
  await farm.click();
  await expect(farm).toHaveAttribute("data-active", "loop");
  await page.getByRole("button", { name: "Lock" }).click();
  await expect(farm).not.toHaveAttribute("data-active");
  const presses = (await calls(page)).filter((c) => c.cmd === "press").map((c) => c.args);
  expect(presses).toEqual([
    { componentId: "farm", viewKey: "root/world" },
    { componentId: "farm", viewKey: "root/world" },
    { componentId: "farm", viewKey: "root/world" },
    { componentId: "lock", viewKey: "root/world" },
  ]);
});

/** What the UI asked of a button that repeats: its presses and its releases, in order. */
async function repeatCalls(page: Page) {
  return (await calls(page)).filter((c) => c.cmd === "press" || c.cmd === "release_press");
}

test("a held repeat button sends while held", async ({ page }) => {
  await installFakeBackend(page, REPEAT_TEMPLATE);
  await page.goto("/");
  const zoom = page.getByRole("button", { name: "Zoom" });
  await expect(zoom).toBeVisible();
  const b = await box(zoom);
  const down = { cmd: "press", args: { componentId: "zoom", viewKey: "root/world", gesture: "down" } };
  const release = { cmd: "release_press", args: { componentId: "zoom" } };

  // The mouse going down starts it at once: Rust sends its keys now and every 100 ms, and the
  // button beats as a loop does, at most twice a second.
  await page.mouse.move(b.x + b.width / 2, b.y + b.height / 2);
  await page.mouse.down();
  await expect.poll(() => repeatCalls(page)).toEqual([down]);
  await expect(zoom).toHaveAttribute("data-active", "loop");
  await expect(zoom).toHaveAttribute("data-active-effect", "pulse");
  await expect(zoom).toHaveCSS("animation-duration", "0.5s");
  // Held, it stays on, and the UI sends nothing more: the repeating is Rust's.
  await page.waitForTimeout(500);
  await expect(zoom).toHaveAttribute("data-active", "loop");
  expect(await repeatCalls(page)).toEqual([down]);

  // The lift stops it, and is no tap.
  await page.mouse.up();
  await expect.poll(() => repeatCalls(page)).toEqual([down, release]);
  await expect(zoom).not.toHaveAttribute("data-active");
  await page.waitForTimeout(300);
  expect(await repeatCalls(page)).toEqual([down, release]);

  // Leaving the button, straight down onto an empty cell, stops it too, and the lift after
  // sends nothing.
  await page.mouse.down();
  await expect(zoom).toHaveAttribute("data-active", "loop");
  await page.mouse.move(b.x + b.width / 2, b.y + b.height * 1.5, { steps: 4 });
  await expect.poll(() => repeatCalls(page)).toEqual([down, release, down, release]);
  await expect(zoom).not.toHaveAttribute("data-active");
  await page.mouse.up();
  await page.waitForTimeout(300);
  expect(await repeatCalls(page)).toEqual([down, release, down, release]);

  // Enter sends its keys once, as a tap, and starts nothing.
  await zoom.focus();
  await page.keyboard.press("Enter");
  await expect
    .poll(() => repeatCalls(page))
    .toEqual([down, release, down, release, { cmd: "press", args: { componentId: "zoom", viewKey: "root/world" } }]);
  await expect(zoom).not.toHaveAttribute("data-active");
});

test("a running loop does not beat when the system asks for less motion", async ({ page }) => {
  await page.emulateMedia({ reducedMotion: "reduce" });
  await installFakeBackend(page, { ...LOOP_TEMPLATE, motion: "system" });
  await page.goto("/");
  const farm = page.getByRole("button", { name: "Farm" });
  await farm.click();
  await expect(farm).toHaveAttribute("data-active", "loop");
  // A fixed border of `color.button.background.toggled` instead of the beat.
  await expect(farm).toHaveCSS("animation-name", "none");
  await expect(farm).toHaveCSS("border-top-color", "rgb(224, 176, 92)");
});

test("a swipe from a blank point changes page and selects no text", async ({ page }) => {
  await page.goto("/");
  await expect(page.getByRole("button", { name: "Volume up" })).toBeVisible();

  await swipe(page, await blankPoint(page), SWIPE_LEFT);

  await expect(page.getByRole("button", { name: "Browser" })).toBeVisible();
  expect(await page.evaluate(() => window.getSelection()?.toString() ?? "")).toBe("");
});

test("a swipe that starts on a button changes page without pressing it", async ({ page }) => {
  await page.goto("/");
  const volumeUp = await box(page.getByRole("button", { name: "Volume up" }));

  // A short, fast flick released over the same button: the browser would
  // click it, so only the drag guard keeps it from being pressed.
  const y = volumeUp.y + volumeUp.height / 2;
  await page.mouse.move(volumeUp.x + volumeUp.width - 4, y);
  await page.mouse.down();
  await page.mouse.move(volumeUp.x + 4, y, { steps: 3 });
  await page.mouse.up();

  await expect(page.getByRole("button", { name: "Browser" })).toBeVisible();
  const presses = (await calls(page)).filter((c) => c.cmd === "press");
  expect(presses).toEqual([]);
});

test("a press sends the key of the view it was seen on", async ({ page }) => {
  await page.goto("/");
  await expect(page.getByRole("button", { name: "Volume up" })).toBeVisible();
  await swipe(page, await blankPoint(page), SWIPE_LEFT);

  await page.getByRole("button", { name: "Browser" }).click();

  await expect
    .poll(async () => (await calls(page)).filter((c) => c.cmd === "press"))
    .toEqual([{ cmd: "press", args: { componentId: "browser", viewKey: "root/gear" } }]);
});

test("a launch button asks to open its launcher", async ({ page }) => {
  await installFakeBackend(page, LAUNCH_TEMPLATE);
  await page.goto("/");
  const notes = page.getByRole("button", { name: "Notes" });
  await expect(notes).not.toHaveAttribute("aria-disabled");

  await notes.click();

  await expect
    .poll(async () => (await calls(page)).filter((c) => c.cmd === "press").map((c) => c.args))
    .toEqual([{ componentId: "notes", viewKey: "root/world" }]);
  expect(await launched(page)).toEqual(["notes"]);
  // Opening an application leaves the panel where it was.
  expect(await viewKey(page)).toBe("root/world");
  await expect(page.getByRole("button", { name: "Volume up" })).toBeVisible();

  // With the lock on, it is dimmed and opens nothing, as Rust's default for `app.launch`.
  await page.getByRole("button", { name: "Lock" }).click();
  await expect(notes).toHaveAttribute("aria-disabled", "true");
  await notes.click({ force: true });
  await expect.poll(async () => (await calls(page)).filter((c) => c.cmd === "press").length).toBe(3);
  expect(await launched(page)).toEqual(["notes"]);
});

/** The default pages with a long press on Volume up. */
const WITH_A_LONG_PRESS = {
  pages: [[{ ...game("volume_up", "Volume up", 0, 0), longPress: { enabled: true } }, game("volume_down", "Volume down", 0, 1)]],
  pageIds: ["world"],
};

test("a held button fires its long press", async ({ page }) => {
  await installFakeBackend(page, WITH_A_LONG_PRESS);
  await page.goto("/");
  const volumeUp = await box(page.getByRole("button", { name: "Volume up" }));

  await page.mouse.move(volumeUp.x + volumeUp.width / 2, volumeUp.y + volumeUp.height / 2);
  await page.mouse.down();
  await page.waitForTimeout(600);
  // Still held: the long press already went out, as the time came.
  const held = (await calls(page)).filter((c) => c.cmd === "press");
  expect(held).toEqual([{ cmd: "press", args: { componentId: "volume_up", viewKey: "root/world", gesture: "longPress" } }]);
  await page.mouse.up();

  // Lifting after it is no tap.
  await page.waitForTimeout(300);
  const presses = (await calls(page)).filter((c) => c.cmd === "press");
  expect(presses).toEqual(held);
});

test("a quick click on a long-press button is a tap", async ({ page }) => {
  await installFakeBackend(page, WITH_A_LONG_PRESS);
  await page.goto("/");

  await page.getByRole("button", { name: "Volume up" }).click();

  await expect
    .poll(async () => (await calls(page)).filter((c) => c.cmd === "press"))
    .toEqual([{ cmd: "press", args: { componentId: "volume_up", viewKey: "root/world" } }]);
  // No long press follows the tap.
  await page.waitForTimeout(700);
  expect((await calls(page)).filter((c) => c.cmd === "press")).toHaveLength(1);
});

/** The default pages with a double tap on Volume up, which waits 500 ms for a second tap. */
const WITH_A_DOUBLE_TAP = {
  pages: [[{ ...game("volume_up", "Volume up", 0, 0), doubleTap: { enabled: true } }, game("volume_down", "Volume down", 0, 1)]],
  pageIds: ["world"],
  gestures: { doubleTapMs: 500 },
};

/** The presses the UI sent the fake backend, in order. */
async function pressesOf(page: Page) {
  return (await calls(page)).filter((c) => c.cmd === "press");
}

test("a double click fires the double tap", async ({ page }) => {
  await installFakeBackend(page, WITH_A_DOUBLE_TAP);
  await page.goto("/");

  await page.getByRole("button", { name: "Volume up" }).dblclick();

  await expect
    .poll(() => pressesOf(page))
    .toEqual([{ cmd: "press", args: { componentId: "volume_up", viewKey: "root/world", gesture: "doubleTap" } }]);
  // Neither click is a tap of its own, after the window either.
  await page.waitForTimeout(700);
  expect(await pressesOf(page)).toHaveLength(1);
});

test("a single click on a double-tap button comes after the window", async ({ page }) => {
  await installFakeBackend(page, WITH_A_DOUBLE_TAP);
  await page.goto("/");

  await page.getByRole("button", { name: "Volume up" }).click();
  const clicked = Date.now();
  // Still waiting for a second click.
  await page.waitForTimeout(300);
  expect(await pressesOf(page)).toEqual([]);

  await expect
    .poll(() => pressesOf(page))
    .toEqual([{ cmd: "press", args: { componentId: "volume_up", viewKey: "root/world" } }]);
  expect(Date.now() - clicked).toBeGreaterThanOrEqual(500);
  // A button without a double tap never waits.
  await page.getByRole("button", { name: "Volume down" }).click();
  expect((await pressesOf(page)).at(-1)).toEqual({ cmd: "press", args: { componentId: "volume_down", viewKey: "root/world" } });
});

test("a drag that starts in the window keeps the waiting tap", async ({ page }) => {
  await installFakeBackend(page, WITH_A_DOUBLE_TAP);
  await page.goto("/");

  // A tap on Volume up, then, inside its 500 ms window, a short drag over
  // Volume down held until the window is over: the drag sends nothing, and the
  // tap waiting on Volume up still goes out.
  await page.getByRole("button", { name: "Volume up" }).click();
  const c = await box(page.getByRole("button", { name: "Volume down" }));
  await page.mouse.move(c.x + c.width / 2, c.y + c.height / 2);
  await page.mouse.down();
  await page.mouse.move(c.x + c.width / 2 + 40, c.y + c.height / 2, { steps: 5 });
  await page.waitForTimeout(700);
  await page.mouse.up();

  await expect
    .poll(() => pressesOf(page))
    .toEqual([{ cmd: "press", args: { componentId: "volume_up", viewKey: "root/world" } }]);
});

test("Enter on a double-tap button is a tap at once", async ({ page }) => {
  await installFakeBackend(page, WITH_A_DOUBLE_TAP);
  await page.goto("/");

  await page.getByRole("button", { name: "Volume up" }).focus();
  await page.keyboard.press("Enter");

  // At once: well before the 500 ms a click would wait.
  await expect
    .poll(() => pressesOf(page), { timeout: 250 })
    .toEqual([{ cmd: "press", args: { componentId: "volume_up", viewKey: "root/world" } }]);
  // Nothing more comes after the window.
  await page.waitForTimeout(700);
  expect(await pressesOf(page)).toHaveLength(1);
});

test("a right click opens no menu and is cancelled", async ({ page }) => {
  await page.goto("/");
  const volumeUp = await box(page.getByRole("button", { name: "Volume up" }));
  // Listening on the window, the last stop of the event: whatever the page
  // does to it has been done by then.
  await page.evaluate(() => {
    const seen: boolean[] = [];
    (window as unknown as { menus: boolean[] }).menus = seen;
    window.addEventListener("contextmenu", (e) => seen.push(e.defaultPrevented));
  });

  await page.mouse.click(volumeUp.x + volumeUp.width / 2, volumeUp.y + volumeUp.height / 2, { button: "right" });

  await expect
    .poll(() => page.evaluate(() => (window as unknown as { menus: boolean[] }).menus))
    .toEqual([true]);
  // Nor does it press: only the main button does.
  expect((await calls(page)).filter((c) => c.cmd === "press")).toEqual([]);
});

test("the leaving page cannot be pressed during a change", async ({ page }) => {
  await page.goto("/");
  await expect(page.getByRole("button", { name: "Volume up" })).toBeVisible();
  await swipe(page, await blankPoint(page), SWIPE_LEFT);

  // As soon as the new page comes in, the centre of Volume up on the page
  // leaving; and from then on, every click with how many pages were on screen.
  const target = await page.evaluate(async () => {
    while (document.querySelectorAll(".page-slide").length < 2) {
      await new Promise((resolve) => requestAnimationFrame(resolve));
    }
    const w = window as unknown as { clickSlides: number[] };
    w.clickSlides = [];
    document.addEventListener("click", () => w.clickSlides.push(document.querySelectorAll(".page-slide").length), {
      capture: true,
    });
    const button = [...document.querySelectorAll(".page-slide button")].find((b) => b.textContent === "Volume up");
    if (!button) throw new Error("no Volume up on the page leaving");
    const r = button.getBoundingClientRect();
    return { x: r.x + r.width / 2, y: r.y + r.height / 2 };
  });
  await page.mouse.click(target.x, target.y);

  await expect(page.locator(".page-slide")).toHaveCount(1);
  // The click came while both pages were on screen, and pressed nothing.
  expect(await page.evaluate(() => (window as unknown as { clickSlides: number[] }).clickSlides)).toEqual([2]);
  expect((await calls(page)).filter((c) => c.cmd === "press")).toEqual([]);
});

test("with the lock on, a swipe does not change page", async ({ page }) => {
  await page.goto("/");
  await page.getByRole("button", { name: "Lock" }).click();
  await expect(page.getByRole("button", { name: "Lock", exact: true })).toHaveAttribute("aria-pressed", "true");

  // Mid-drag, the page does not follow the pointer.
  const from = await blankPoint(page);
  const before = await box(page.locator(".page-surface"));
  await page.mouse.move(from.x, from.y);
  await page.mouse.down();
  await page.mouse.move(from.x - 200, from.y, { steps: 8 });
  expect((await box(page.locator(".page-surface"))).x).toBe(before.x);
  await page.mouse.up();

  await expect(page.getByRole("button", { name: "Volume up" })).toBeVisible();
  expect((await calls(page)).filter((c) => c.cmd === "navigate")).toEqual([]);
});

test("a template can let the swipe through the lock", async ({ page }) => {
  await installFakeBackend(page, { swipeWhenLocked: true });
  await page.goto("/");
  await page.getByRole("button", { name: "Lock" }).click();
  await expect(page.getByRole("button", { name: "Lock", exact: true })).toHaveAttribute("aria-pressed", "true");

  await swipe(page, await blankPoint(page), SWIPE_LEFT);

  await expect(page.getByRole("button", { name: "Browser" })).toBeVisible();
  await expect(page.getByRole("button", { name: "Lock", exact: true })).toHaveAttribute("aria-pressed", "true");
  expect((await calls(page)).filter((c) => c.cmd === "navigate")).toEqual([
    { cmd: "navigate", args: { intent: { kind: "nextPage" } } },
  ]);
});

test("a key the template locks is dimmed while locked", async ({ page }) => {
  await installFakeBackend(page, LOCK_RULES_TEMPLATE);
  await page.goto("/");
  const quiet = page.getByRole("button", { name: "Quiet" });
  const next = page.getByRole("button", { name: "Next" });
  await expect(quiet).not.toHaveAttribute("aria-disabled");
  await page.getByRole("button", { name: "Lock" }).click();
  await expect(page.getByRole("button", { name: "Lock", exact: true })).toHaveAttribute("aria-pressed", "true");

  // Dimmed, it still presses: Rust refuses it and the page stays. That it sends no key is
  // shown in Rust, where the keys go out.
  await expect(quiet).toHaveAttribute("aria-disabled", "true");
  // `force`: Playwright waits for a dimmed button to be enabled; a finger does not.
  await quiet.click({ force: true });
  await expect
    .poll(async () => (await calls(page)).filter((c) => c.cmd === "press").map((c) => c.args))
    .toEqual([
      { componentId: "lock", viewKey: "root/world" },
      { componentId: "quiet", viewKey: "root/world" },
    ]);
  // The backend's view, not only what is on screen: a page leaving in its animation is still visible.
  expect(await viewKey(page)).toBe("root/world");
  await expect(page.getByRole("button", { name: "Volume up" })).toBeVisible();

  // The template lets its Next button through the lock.
  await expect(next).not.toHaveAttribute("aria-disabled");
  await next.click();
  await expect(page.getByRole("button", { name: "Browser" })).toBeVisible();
  expect(await viewKey(page)).toBe("root/gear");
  await expect(page.getByRole("button", { name: "Lock", exact: true })).toHaveAttribute("aria-pressed", "true");
});

test("the mouse button shows whether the mouse is kept off, and a tap flips it", async ({ page }) => {
  await installFakeBackend(page, {
    sidebar: [
      app("lock", "Lock", "toggle_lock", 0),
      app("mouse", "Mouse", "toggle_mouse_guard", 1),
      app("quit", "Quit", "quit", 2),
    ],
  });
  await page.goto("/");
  const mouse = page.getByRole("button", { name: "Mouse" });
  // Kept off before the user chooses.
  await expect(mouse).toHaveAttribute("aria-pressed", "true");

  await mouse.click();
  await expect(mouse).toHaveAttribute("aria-pressed", "false");

  // The lock lets it through.
  await page.getByRole("button", { name: "Lock" }).click();
  await expect(page.getByRole("button", { name: "Lock", exact: true })).toHaveAttribute("aria-pressed", "true");
  await expect(mouse).not.toHaveAttribute("aria-disabled");
  await mouse.click();
  await expect(mouse).toHaveAttribute("aria-pressed", "true");
  expect((await calls(page)).filter((c) => c.cmd === "press").map((c) => c.args)).toEqual([
    { componentId: "mouse", viewKey: "root/world" },
    { componentId: "lock", viewKey: "root/world" },
    { componentId: "mouse", viewKey: "root/world" },
  ]);
});

for (const side of ["left", "right"] as const) {
  test(`the sidebar sits on the ${side} of the page, at the same height`, async ({ page }) => {
    await installFakeBackend(page, { sidebarSide: side });
    await page.goto("/");
    await expect(page.getByRole("button", { name: "Volume up" })).toBeVisible();

    const aside = await box(page.getByRole("complementary", { name: "Sidebar" }));
    const area = await box(page.getByRole("region", { name: "Page" }));
    expect(aside.y).toBe(area.y);
    // Between them they fill the window's width: the page takes what the sidebar leaves.
    expect(aside.width + area.width).toBe(page.viewportSize()!.width);
    if (side === "left") expect(aside.x + aside.width).toBeLessThanOrEqual(area.x);
    else expect(area.x + area.width).toBeLessThanOrEqual(aside.x);
  });
}

test("an error from the backend shows inside the window", async ({ page }) => {
  await installFakeBackend(page, {
    failPress: { componentId: "volume_up", error: "Windows did not accept the key: gone" },
  });
  await page.goto("/");
  await page.getByRole("button", { name: "Volume up" }).click();

  const alert = page.getByRole("alert");
  await expect(alert.locator("p")).toHaveText(['"Volume up" did not work', "Windows did not accept the key: gone"]);
  const b = await box(alert);
  expect(b.y + b.height).toBeLessThanOrEqual(page.viewportSize()!.height);
});

test("a drag across the sidebar selects no text", async ({ page }) => {
  await page.goto("/");
  await expect(page.getByRole("button", { name: "Volume up" })).toBeVisible();
  const aside = await box(page.getByRole("complementary", { name: "Sidebar" }));
  const quit = await box(page.getByRole("button", { name: "Quit" }));

  const viewport = page.viewportSize()!;

  // From the sidebar's bottom padding, below the last button, up and across
  // all of them.
  await page.mouse.move(aside.x + aside.width / 2, viewport.height - 4);
  await page.mouse.down();
  await page.mouse.move(aside.x + 2, aside.y + 2, { steps: 10 });
  await page.mouse.up();

  // The buttons stretch down to the sidebar's padding (`size.sidebar.padding` 8px).
  expect(quit.y + quit.height).toBeLessThanOrEqual(viewport.height - 8);
  expect(await page.evaluate(() => window.getSelection()?.toString() ?? "")).toBe("");
});

/** The colour Chromium paints behind a button. */
function backgroundOf(locator: Locator): Promise<string> {
  return locator.evaluate((el) => getComputedStyle(el).backgroundColor);
}

test("without a template theme the buttons take the default from tokens.json", async ({ page }) => {
  await page.goto("/");
  const volumeUp = page.getByRole("button", { name: "Volume up" });
  await expect(volumeUp).toBeVisible();
  // #262a3b, `color.button.background.rest` in design/tokens.json.
  expect(await backgroundOf(volumeUp)).toBe("rgb(38, 42, 59)");
  expect(await backgroundOf(page.getByRole("button", { name: "Lock" }))).toBe("rgb(38, 42, 59)");
});

test("a button with a tone shows the tone's colours", async ({ page }) => {
  await page.goto("/");
  // `Volume down` has `tone: danger` in the contract's template; its style is what Rust sends.
  const volume_down = page.getByRole("button", { name: "Volume down" });
  await expect(volume_down).toBeVisible();
  const colours = (locator: Locator) =>
    locator.evaluate((el) => {
      const style = getComputedStyle(el);
      return [style.backgroundColor, style.color, style.borderTopColor];
    });
  // #491d20, #f7e3e5 and #e23645: `color.tone.danger.*` in design/tokens.json.
  expect(await colours(volume_down)).toEqual(["rgb(73, 29, 32)", "rgb(247, 227, 229)", "rgb(226, 54, 69)"]);
  // Its neighbour, without a tone, keeps the theme.
  expect(await backgroundOf(page.getByRole("button", { name: "Volume up" }))).toBe("rgb(38, 42, 59)");
});

test("a template theme colours the page buttons", async ({ page }) => {
  await installFakeBackend(page, { theme: sliceTheme });
  await page.goto("/");
  const volumeUp = page.getByRole("button", { name: "Volume up" });
  await expect(volumeUp).toBeVisible();
  // #1e1e2e, the override in slice-theme.json.
  expect(await backgroundOf(volumeUp)).toBe("rgb(30, 30, 46)");
});

/** `Medium` keys in the 900×300 window, 8×3 of 80px, laid out as `Fixed keys`. */
const FIXED_GRID = { cols: 8, rows: 3, keySize: 80, mode: "fixed" } as const;

test("in fill mode the buttons cover the page area", async ({ page }) => {
  // The default backend: two buttons side by side on each page, with `Fill screen`.
  await page.goto("/");
  const region = page.getByRole("region", { name: "Page" });
  await expect(region.getByRole("button", { name: "Volume up" })).toBeVisible();
  await expect(region.locator(".plinth-slot")).toHaveCount(0);

  const area = await box(region);
  const [volumeUp, volume_down] = [
    await box(region.getByRole("button", { name: "Volume up" })),
    await box(region.getByRole("button", { name: "Volume down" })),
  ];
  // `size.page.padding` 8 on each side and `size.page.gap` 8 in themes/default.json.
  const padding = 8;
  const gap = 8;
  expect(Math.abs(volumeUp.width + gap + volume_down.width - (area.width - 2 * padding))).toBeLessThanOrEqual(1);
  // From the padding on the left to the padding on the right, and as tall as the page.
  expect(volumeUp.x).toBeCloseTo(area.x + padding, 0);
  expect(volume_down.x + volume_down.width).toBeCloseTo(area.x + area.width - padding, 0);
  expect(volumeUp.height).toBeCloseTo(area.height - 2 * padding, 0);
});

test("buttons sit in the cell their row and col give", async ({ page }) => {
  // `a` and `b` in the first row, `c` in the second row and third column,
  // on 8×3 fixed keys of 80px.
  await installFakeBackend(page, {
    pages: [[game("a", "A", 0, 0), game("b", "B", 0, 1), game("c", "C", 1, 2)]],
    grid: FIXED_GRID,
  });
  await page.goto("/");
  await expect(page.getByRole("button", { name: "A", exact: true })).toBeVisible();

  const area = await box(page.getByRole("region", { name: "Page" }));
  const [a, b, c] = await Promise.all(["A", "B", "C"].map((name) => box(page.getByRole("button", { name, exact: true }))));
  // `size.page.padding` 8 and `size.page.gap` 8 in themes/default.json.
  const padding = 8;
  const gap = 8;
  const key = 80;
  // The grid of 8×3 keys is centred inside the page's padding, so its first
  // cell starts half the room left over in from the padding.
  const gridWidth = 8 * key + 7 * gap;
  const gridHeight = 3 * key + 2 * gap;
  const left = area.x + padding + (area.width - 2 * padding - gridWidth) / 2;
  const top = area.y + padding + (area.height - 2 * padding - gridHeight) / 2;
  expect(a.x).toBeCloseTo(left, 1);
  expect(a.y).toBeCloseTo(top, 1);
  expect(b.y).toBeCloseTo(a.y, 1);
  expect(b.x).toBeCloseTo(a.x + key + gap, 1);
  expect(c.y).toBeCloseTo(a.y + key + gap, 1);
  expect(c.x).toBeCloseTo(a.x + 2 * (key + gap), 1);
  // Every cell is a key of the same size.
  for (const button of [a, b, c]) {
    expect(button.width).toBeCloseTo(key, 1);
    expect(button.height).toBeCloseTo(key, 1);
  }
});

test("keys are squares of the key size", async ({ page }) => {
  // A page of buttons in both rows, and a wider key size.
  await installFakeBackend(page, {
    pages: [[game("a", "A", 0, 0), game("b", "B", 0, 1), game("c", "C", 1, 0), game("d", "D", 1, 6)]],
    grid: { cols: 7, rows: 2, keySize: 96, mode: "fixed" },
  });
  await page.goto("/");
  await expect(page.getByRole("button", { name: "A", exact: true })).toBeVisible();

  const buttons = page.getByRole("region", { name: "Page" }).getByRole("button");
  await expect(buttons).toHaveCount(4);
  for (const button of await buttons.all()) {
    const b = await box(button);
    expect(Math.abs(b.width - b.height)).toBeLessThan(1);
    expect(b.width).toBeCloseTo(96, 1);
  }
});

test("empty slots are not buttons", async ({ page }) => {
  // The default backend: two buttons on each page, on 8×3 fixed keys.
  await installFakeBackend(page, { grid: FIXED_GRID });
  await page.goto("/");
  const region = page.getByRole("region", { name: "Page" });
  await expect(region.getByRole("button", { name: "Volume up" })).toBeVisible();

  await expect(region.locator(".plinth-slot")).toHaveCount(22);
  await expect(region.getByRole("button")).toHaveCount(2);
  // A slot is seen, the size of a key, and a tap on it presses nothing.
  const slot = await box(region.locator(".plinth-slot").last());
  expect(slot.width).toBeCloseTo(80, 1);
  expect(slot.height).toBeCloseTo(80, 1);
  await page.mouse.click(slot.x + slot.width / 2, slot.y + slot.height / 2);
  expect((await calls(page)).filter((call) => call.cmd === "press")).toEqual([]);
});

test("a 2x1 button covers two cells", async ({ page }) => {
  // A 2×3 grid: `wide` over the first two columns of the first row, `b` in
  // the third, and `c`, `d` and `e` one per cell of the second row.
  await installFakeBackend(page, {
    pages: [
      [
        spanning(game("wide", "Wide", 0, 0), 1, 2),
        game("b", "B", 0, 2),
        game("c", "C", 1, 0),
        game("d", "D", 1, 1),
        game("e", "E", 1, 2),
      ],
    ],
  });
  await page.goto("/");
  await expect(page.getByRole("button", { name: "Wide" })).toBeVisible();

  const [wide, b, c, d] = await Promise.all(["Wide", "B", "C", "D"].map((name) => box(page.getByRole("button", { name, exact: true }))));
  // `size.page.gap` 8 in themes/default.json.
  const gap = 8;
  // Two cells and the gap between them, over `c` and `d`, one row high.
  expect(wide.width).toBeCloseTo(c.width + gap + d.width, 1);
  expect(wide.width).toBeCloseTo(2 * b.width + gap, 1);
  expect(wide.x).toBeCloseTo(c.x, 1);
  expect(wide.x + wide.width).toBeCloseTo(d.x + d.width, 1);
  expect(wide.height).toBeCloseTo(b.height, 1);
  expect(wide.y).toBeCloseTo(b.y, 1);
  expect(b.x).toBeCloseTo(wide.x + wide.width + gap, 1);
});

for (const [name, theme] of [
  ["default", defaultTheme.vars],
  ["max", maxTheme],
] as const) {
  test(`with the ${name} theme the sidebar is as wide as its token and the page takes the rest`, async ({ page }) => {
    await installFakeBackend(page, { theme });
    await page.goto("/");
    await expect(page.getByRole("button", { name: "Volume up" })).toBeVisible();

    const aside = await box(page.getByRole("complementary", { name: "Sidebar" }));
    const area = await box(page.getByRole("region", { name: "Page" }));
    expect(aside.width).toBe(Number.parseInt(theme["--plinth-size-sidebar-width"], 10));
    expect(aside.width + area.width).toBe(page.viewportSize()!.width);
  });
}

test("with the max theme Quit stays inside the window", async ({ page }) => {
  // The sidebar of the template the max theme fixture is drawn on
  // (first-keys), below the indicator strip, with Quit last: `check_fit`
  // gives 2·24 + 24 + 3·(44 + 16) = 252 ≤ 300, and four buttons, 312, do not fit.
  await installFakeBackend(page, {
    theme: maxTheme,
    sidebar: [
      app("lock", "Lock", "toggle_lock", 0),
      app("mouse", "Mouse", "toggle_mouse_guard", 1),
      app("quit", "Quit", "quit", 2),
    ],
  });
  await page.goto("/");
  const quit = page.getByRole("button", { name: "Quit" });
  await expect(quit).toBeVisible();

  const b = await box(quit);
  const viewport = page.viewportSize()!;
  expect(b.x).toBeGreaterThanOrEqual(0);
  expect(b.y).toBeGreaterThanOrEqual(0);
  expect(b.x + b.width).toBeLessThanOrEqual(viewport.width);
  expect(b.y + b.height).toBeLessThanOrEqual(viewport.height);
  // Nothing covers it: a tap on its centre lands on Quit.
  const hit = await page.evaluate(
    ({ x, y }) => document.elementFromPoint(x, y)?.closest("button")?.textContent ?? null,
    { x: b.x + b.width / 2, y: b.y + b.height / 2 },
  );
  expect(hit).toBe("Quit");
});

test("a hostile theme value never reaches the panel and fetches nothing", async ({ page }) => {
  // Neither can reach the page from Rust, which writes every value from
  // numbers; `themeStyle` is the last barrier if one ever did.
  const hostile = {
    ...defaultTheme.vars,
    "--plinth-color-panel-background": "url(http://127.0.0.1:9/value)",
    "background-image": "url(http://127.0.0.1:9/name)",
  };
  await installFakeBackend(page, { theme: hostile });
  const requests: string[] = [];
  page.on("request", (request) => requests.push(request.url()));

  await page.goto("/");
  await expect(page.getByRole("button", { name: "Volume up" })).toBeVisible();
  await page.waitForLoadState("networkidle");

  const panel = await page.locator(".panel").evaluate((el) => {
    const style = getComputedStyle(el);
    return {
      variable: style.getPropertyValue("--plinth-color-panel-background"),
      image: style.backgroundImage,
    };
  });
  expect(panel).toEqual({ variable: "", image: "none" });
  expect(requests.filter((url) => url.startsWith("http://127.0.0.1:9/"))).toEqual([]);
});

test("a button held down shows the pressed colour", async ({ page }) => {
  await page.goto("/");
  const volumeUp = page.getByRole("button", { name: "Volume up" });
  await expect(volumeUp).toBeVisible();
  const b = await box(volumeUp);

  await page.mouse.move(b.x + b.width / 2, b.y + b.height / 2);
  await page.mouse.down();
  // #343a55, `color.button.background.pressed`, once the press feedback has run.
  await expect.poll(() => backgroundOf(volumeUp)).toBe("rgb(52, 58, 85)");
  await page.mouse.up();
  await expect.poll(() => backgroundOf(volumeUp)).toBe("rgb(38, 42, 59)");
});

test("Quit keeps its colours under a template theme", async ({ page }) => {
  await installFakeBackend(page, { theme: sliceTheme });
  await page.goto("/");
  const quit = page.getByRole("button", { name: "Quit" });
  await expect(quit).toBeVisible();
  // The theme reaches the other buttons (#1e1e2e)…
  expect(await backgroundOf(page.getByRole("button", { name: "Lock" }))).toBe("rgb(30, 30, 46)");
  // …but Quit keeps the fixed `color.quit.background` #b23a48 and `color.quit.text` #ffffff.
  expect(await quit.evaluate((el) => [getComputedStyle(el).backgroundColor, getComputedStyle(el).color])).toEqual([
    "rgb(178, 58, 72)",
    "rgb(255, 255, 255)",
  ]);
});

test("a styled button shows its own colour and its neighbour keeps the theme", async ({ page }) => {
  // Under a template theme (slice-theme.json, #1e1e2e), one button with the
  // four colours of its own `style`, as Rust sends them, and one without.
  await installFakeBackend(page, {
    theme: sliceTheme,
    pages: [
      [
        {
          ...game("styled", "Styled", 0, 0),
          style: {
            "--plinth-color-button-background-rest": "#7a1f2b",
            "--plinth-color-button-text-rest": "#ffffff",
            "--plinth-color-button-border": "#f2c14e",
            "--plinth-color-button-background-pressed": "#9b2c3a",
          },
        },
        game("plain", "Plain", 0, 1),
      ],
    ],
  });
  await page.goto("/");
  const styled = page.getByRole("button", { name: "Styled" });
  const plain = page.getByRole("button", { name: "Plain" });
  await expect(styled).toBeVisible();

  const colours = (locator: Locator) =>
    locator.evaluate((el) => {
      const style = getComputedStyle(el);
      return [style.backgroundColor, style.color, style.borderTopColor];
    });
  expect(await colours(styled)).toEqual(["rgb(122, 31, 43)", "rgb(255, 255, 255)", "rgb(242, 193, 78)"]);
  // The neighbour keeps the template theme, and the defaults it leaves alone.
  expect(await colours(plain)).toEqual(["rgb(30, 30, 46)", "rgb(230, 232, 240)", "rgb(98, 106, 144)"]);

  // Held down, the styled button shows its own pressed colour.
  const b = await box(styled);
  await page.mouse.move(b.x + b.width / 2, b.y + b.height / 2);
  await page.mouse.down();
  await expect.poll(() => backgroundOf(styled)).toBe("rgb(155, 44, 58)");
  await page.mouse.up();
  await expect.poll(() => backgroundOf(styled)).toBe("rgb(122, 31, 43)");
  expect(await backgroundOf(plain)).toBe("rgb(30, 30, 46)");
});

/** Quit in the sidebar, which the default template has last. */
const sidebarQuit = (page: Page) => page.getByRole("complementary", { name: "Sidebar" }).getByRole("button", { name: "Quit" });

/** The presses of Quit the backend has seen. */
async function quitPresses(page: Page) {
  return (await calls(page)).filter((c) => c.cmd === "press" && (c.args as { componentId: string }).componentId === "quit");
}

test("Quit asks first and Cancel keeps Plinth open", async ({ page }) => {
  await page.goto("/");
  await sidebarQuit(page).click();

  const dialog = page.getByRole("alertdialog", { name: "Quit Plinth?" });
  await expect(dialog).toBeVisible();
  await expect(dialog).toContainText("The panel closes and stops sending keys.");
  expect(await quitPresses(page)).toEqual([]);

  await dialog.getByRole("button", { name: "Cancel" }).click();

  await expect(dialog).toHaveCount(0);
  await page.waitForTimeout(300);
  expect(await quitPresses(page)).toEqual([]);
});

test("confirming Quit sends its press", async ({ page }) => {
  await page.goto("/");
  await sidebarQuit(page).click();
  const dialog = page.getByRole("alertdialog", { name: "Quit Plinth?" });

  await dialog.getByRole("button", { name: "Quit" }).click();

  await expect.poll(() => quitPresses(page)).toEqual([{ cmd: "press", args: { componentId: "quit", viewKey: "root/world" } }]);
  await expect(dialog).toHaveCount(0);
});

test("the open dialog covers the panel", async ({ page }) => {
  await page.goto("/");
  const volumeUp = await box(page.getByRole("button", { name: "Volume up" }));
  await sidebarQuit(page).click();
  const dialog = page.getByRole("alertdialog", { name: "Quit Plinth?" });
  await expect(dialog).toBeVisible();

  // A click where Volume up is lands on the dimmed layer, not on the button.
  await page.mouse.click(volumeUp.x + volumeUp.width / 2, volumeUp.y + volumeUp.height / 2);

  await expect(dialog).toHaveCount(0);
  await page.waitForTimeout(300);
  expect((await calls(page)).filter((c) => c.cmd === "press")).toEqual([]);
});

// --- The question about changing template ---

/** A template of the user that shows one button, called `button`. */
const mine = (name: string, button: string): FakeTemplate => ({
  key: `${name}.yaml`,
  label: name,
  shows: { pages: [[game("only", button, 0, 0)]] },
});

/** Enshrouded in use with `niebla/`, `LOOP_TEMPLATE`, on the panel; the user's own is `desktop/`. */
const IN_ENSHROUDED: FakeOptions = {
  ...LOOP_TEMPLATE,
  templates: {
    active: { key: "niebla/", label: "niebla/" },
    app: "Enshrouded",
    waiting: { key: "builtin:desktop/", label: "desktop/" },
    user: [{ key: "niebla/", label: "niebla/", shows: LOOP_TEMPLATE }, mine("raid", "Ready check"), mine("work", "Mute")],
  },
  applications: {
    saved: [{ program: "enshrouded.exe", name: "Enshrouded", template: "niebla/" }],
    inUse: "enshrouded.exe",
  },
};

/** The question of whether to change to the template `asked`. */
const question = (page: Page, asked: string) =>
  page.getByRole("alertdialog", { name: `Change to \`${asked}\`?`, exact: true });

/** What the panel sent of its own: its presses, its moves and its answers. */
const sent = async (page: Page) =>
  (await calls(page)).filter(({ cmd }) => ["press", "release_press", "navigate", "answer_template_question"].includes(cmd));

const answered = (id: number, change: boolean) => ({ cmd: "answer_template_question", args: { id, change } });
const FARM = { cmd: "press", args: { componentId: "farm", viewKey: "root/world" } };

/** Until the panel hears of the questions: one asked before would be lost. */
async function openPanel(page: Page, options: FakeOptions): Promise<void> {
  await installFakeBackend(page, options);
  await page.goto("/");
  await expect(page.getByRole("button", { name: "Volume up" })).toBeVisible();
  await expect
    .poll(async () => (await calls(page)).filter(({ cmd }) => cmd === "plugin:event|listen").map(({ args }) => (args as { event: string }).event))
    .toContain("template-question");
}

test("a template picked with an application in use is asked about, and a loop goes on until Change", async ({ page }) => {
  await openPanel(page, IN_ENSHROUDED);
  const farm = page.getByRole("button", { name: "Farm" });
  await farm.click();
  await expect(farm).toHaveAttribute("data-active", "loop");

  await emitTemplatePicked(page, "raid.yaml");
  const dialog = question(page, "raid");
  await expect(dialog).toBeVisible();
  await expect(dialog).toHaveAccessibleDescription("Enshrouded uses `niebla/`.");
  await expect(dialog.getByRole("button")).toHaveText(["Keep `niebla/`", "Change"]);
  // Nothing has changed under it.
  await expect(farm).toHaveAttribute("data-active", "loop");
  expect(await viewKey(page)).toBe("root/world");
  expect(await sent(page)).toEqual([FARM]);
  // It takes no focus.
  expect(await dialog.evaluate((element) => element.contains(document.activeElement))).toBe(false);

  await dialog.getByRole("button", { name: "Change", exact: true }).click();
  await expect(page.getByRole("button", { name: "Ready check" })).toBeVisible();
  await expect(farm).toHaveCount(0);
  await expect(dialog).toHaveCount(0);
  expect(await sent(page)).toEqual([FARM, answered(1, true)]);
});

for (const { how, keep } of [
  {
    how: "Keep",
    keep: (page: Page) => question(page, "raid").getByRole("button", { name: "Keep `niebla/`", exact: true }).click(),
  },
  {
    how: "a click outside it",
    keep: async (page: Page) => {
      const { x, y } = await box(page.getByRole("button", { name: "Volume up" }));
      await page.mouse.click(x + 5, y + 5);
    },
  },
]) {
  test(`${how} leaves the template, its page and its loop as they were`, async ({ page }) => {
    await openPanel(page, IN_ENSHROUDED);
    const farm = page.getByRole("button", { name: "Farm" });
    await farm.click();
    await emitTemplatePicked(page, "raid.yaml");
    await expect(question(page, "raid")).toBeVisible();

    await keep(page);
    await expect(question(page, "raid")).toHaveCount(0);
    await expect.poll(() => sent(page)).toEqual([FARM, answered(1, false)]);
    await expect(farm).toHaveAttribute("data-active", "loop");
    // The click after it presses nothing either.
    await page.waitForTimeout(300);
    expect(await sent(page)).toEqual([FARM, answered(1, false)]);

    // The panel is used again, and asked about the next one.
    await page.getByRole("button", { name: "Volume up" }).click();
    await expect.poll(async () => (await sent(page)).length).toBe(3);
    await emitTemplatePicked(page, "raid.yaml");
    await expect(question(page, "raid")).toBeVisible();
  });
}

test("of two templates picked, the last one is asked about", async ({ page }) => {
  await openPanel(page, IN_ENSHROUDED);
  await emitTemplatePicked(page, "raid.yaml");
  await expect(question(page, "raid")).toBeVisible();
  await emitTemplatePicked(page, "work.yaml");
  await expect(question(page, "work")).toBeVisible();
  await expect(page.getByRole("alertdialog")).toHaveCount(1);

  await question(page, "work").getByRole("button", { name: "Change", exact: true }).click();
  await expect(page.getByRole("button", { name: "Mute" })).toBeVisible();
  expect(await sent(page)).toEqual([answered(2, true)]);

  // Changed, it is the one that Keep names, and the application's is still told.
  await emitTemplatePicked(page, "raid.yaml");
  await expect(question(page, "raid")).toHaveAccessibleDescription("Enshrouded uses `niebla/`.");
  await expect(question(page, "raid").getByRole("button")).toHaveText(["Keep `work`", "Change"]);

  // The one on the panel picked again changes nothing: it is as Keep.
  await emitTemplatePicked(page, "work.yaml");
  await expect(page.getByRole("alertdialog")).toHaveCount(0);
  await expect(page.getByRole("button", { name: "Mute" })).toBeVisible();
  expect(await sent(page)).toEqual([answered(2, true)]);
});

test("leaving the application takes the question away with nothing sent", async ({ page }) => {
  await openPanel(page, IN_ENSHROUDED);
  await emitTemplatePicked(page, "raid.yaml");
  await expect(question(page, "raid")).toBeVisible();

  await emitInUse(page, null);
  await expect(page.getByRole("alertdialog")).toHaveCount(0);
  expect(await sent(page)).toEqual([]);
});

test("a question that waits when the panel loads is asked, and stays when it is drawn again", async ({ page }) => {
  await openPanel(page, { ...IN_ENSHROUDED, asked: "raid.yaml" });
  await expect(question(page, "raid")).toBeVisible();

  // Drawn again with another template: only Rust says when the question goes.
  await emitPanelChanged(page, { pages: [[game("other", "Other", 0, 0)]] });
  await expect(page.locator(".page .plinth-button")).toHaveText(["Other"]);
  await expect(question(page, "raid")).toBeVisible();
  await question(page, "raid").getByRole("button", { name: "Keep `niebla/`", exact: true }).click();
  await expect.poll(() => sent(page)).toEqual([answered(1, false)]);
  await expect(page.getByRole("alertdialog")).toHaveCount(0);
});

test("a question takes the place of the quit dialog, which quits nothing", async ({ page }) => {
  await openPanel(page, IN_ENSHROUDED);
  await sidebarQuit(page).click();
  await expect(page.getByRole("alertdialog", { name: "Quit Plinth?" })).toBeVisible();

  await emitTemplatePicked(page, "raid.yaml");
  await expect(question(page, "raid")).toBeVisible();
  await expect(page.getByRole("alertdialog")).toHaveCount(1);

  await question(page, "raid").getByRole("button", { name: "Keep `niebla/`", exact: true }).click();
  // The other one does not come back.
  await expect(page.getByRole("alertdialog")).toHaveCount(0);
  await page.waitForTimeout(300);
  await expect(page.getByRole("alertdialog")).toHaveCount(0);
  expect(await sent(page)).toEqual([answered(1, false)]);
});

test("the mouse button that was down before the question does not answer it", async ({ page }) => {
  await openPanel(page, IN_ENSHROUDED);
  const at = await box(page.getByRole("button", { name: "Volume up" }));
  await page.mouse.move(at.x + 5, at.y + 5);
  await page.mouse.down();
  await emitTemplatePicked(page, "raid.yaml");
  await expect(question(page, "raid")).toBeVisible();
  await page.mouse.up();

  await page.waitForTimeout(300);
  await expect(question(page, "raid")).toBeVisible();
  expect((await sent(page)).filter(({ cmd }) => cmd === "answer_template_question")).toEqual([]);
});

// --- What the panel says fits in it, in each language ---

/**
 * The texts under `scope` that are not whole on screen. The box of a `Range` is the one of all its
 * letters, also those that an ellipsis takes the place of, which `scrollWidth` may not count. The
 * label of a button that hides it is not on screen.
 */
function cutTexts(scope: Locator): Promise<string[]> {
  return scope.evaluate((root) => {
    const cut: string[] = [];
    const texts = document.createTreeWalker(root, NodeFilter.SHOW_TEXT);
    while (texts.nextNode()) {
      const text = texts.currentNode;
      if (text.textContent?.trim() === "") continue;
      if (text.parentElement?.closest(".plinth-visually-hidden")) continue;
      const range = document.createRange();
      range.selectNodeContents(text);
      const letters = range.getBoundingClientRect();
      const limits = [new DOMRect(0, 0, window.innerWidth, window.innerHeight)];
      for (let element = text.parentElement; element !== null; element = element.parentElement) {
        if (getComputedStyle(element).overflow !== "visible") limits.push(element.getBoundingClientRect());
      }
      // Half a pixel of rounding across, and two down: the box of a text is taller than its letters. It
      // is also taller than its line in the font of Windows, and more so the larger the label is.
      const inLine = parseFloat(getComputedStyle(text.parentElement!).lineHeight) || Infinity;
      const down = 2 + Math.max(0, (range.getClientRects()[0].height - inLine) / 2);
      const whole = limits.every(
        (limit) =>
          letters.left >= limit.left - 0.5 &&
          letters.right <= limit.right + 0.5 &&
          letters.top >= limit.top - down &&
          letters.bottom <= limit.bottom + down,
      );
      if (!whole) cut.push(text.textContent ?? "");
    }
    return cut;
  });
}

const REFUSED = "chrome could not be opened: The system cannot find the file specified. (0x80070002)";
const UNREAD = "components `a` and `b` share a cell on page 0";

type Said = { language: string; quit: string[]; question: string[]; strip: string; card: string[] };

/** What Plinth writes on the panel, by its language. The reasons and the names are not its own. */
const SAID: Record<string, Said> = {
  en: {
    language: "English",
    quit: ["Quit Plinth?", "The panel closes and stops sending keys.", "Cancel", "Quit"],
    question: ["Change to `raid`?", "Enshrouded uses `niebla/`.", "Keep `niebla/`", "Change"],
    strip: '"Volume up" did not work',
    card: ["`broken` did not load", "Close"],
  },
  es: {
    language: "Spanish",
    quit: ["¿Salir de Plinth?", "El panel se cierra y deja de enviar teclas.", "Cancelar", "Salir"],
    question: ["¿Cambiar a `raid`?", "Enshrouded usa `niebla/`.", "Conservar `niebla/`", "Cambiar"],
    strip: "«Volume up» no funcionó",
    card: ["`broken` no se cargó", "Cerrar"],
  },
};

/** The rest say what their catalogue has: here it is only looked at whether it is whole. */
for (const { tag, name } of TEN_LANGUAGES) {
  if (tag in SAID) continue;
  const { quit, question, failed, templateError } = CATALOGUES[tag as UiLanguage].panel;
  SAID[tag] = {
    language: name,
    quit: [quit.title, quit.text, quit.cancel, quit.confirm],
    question: [question.title("raid"), question.text("Enshrouded", "niebla/"), question.keep("niebla/"), question.change],
    strip: failed.press("Volume up"),
    card: [templateError.title("broken"), templateError.close],
  };
}

/** The size the panel's window opens with. */
const OWN_WINDOW = { width: 900, height: 300 };

/** The panel of `IN_ENSHROUDED` in the language `tag`, in a window of `size`, once it hears of what Rust tells it. */
async function openSpeaking(page: Page, tag: string, options: FakeOptions = {}, size = OWN_WINDOW): Promise<void> {
  await page.setViewportSize(size);
  await installFakeBackend(page, { ...IN_ENSHROUDED, language: { offered: TEN_LANGUAGES, chosen: tag }, ...options });
  await page.goto(`/?lang=${tag}`);
  await expect(page.getByRole("button", { name: "Volume up" })).toBeVisible();
  const heard = async () =>
    (await calls(page)).filter(({ cmd }) => cmd === "plugin:event|listen").map(({ args }) => (args as { event: string }).event);
  await expect.poll(heard).toEqual(expect.arrayContaining(["template-question", "template-error"]));
}

/** Where the dialogs are whole in every language: with the largest type a theme allows, and on a touch screen. */
const DIALOG_WINDOWS: { where: string; options: FakeOptions; size: typeof OWN_WINDOW }[] = [
  { where: "", options: {}, size: OWN_WINDOW },
  { where: " with the max theme", options: { theme: maxTheme }, size: OWN_WINDOW },
  { where: " on a touch screen", options: {}, size: { width: 1920, height: 480 } },
  { where: " with the max theme on a touch screen", options: { theme: maxTheme }, size: { width: 1920, height: 480 } },
];

/** The lines of a dialog are `title`, `text` and its two buttons, and each is whole. */
async function expectWholeDialog(page: Page, [title, text, ...buttons]: string[]): Promise<void> {
  const dialog = page.getByRole("alertdialog");
  await expect(dialog).toHaveAccessibleName(title);
  await expect(dialog).toHaveAccessibleDescription(text);
  await expect(dialog.getByRole("button")).toHaveText(buttons);
  expect(await cutTexts(dialog)).toEqual([]);
}

for (const [tag, said] of Object.entries(SAID)) {
  for (const { where, options, size } of DIALOG_WINDOWS) {
    test(`the quit dialog is whole in ${said.language}${where}`, async ({ page }) => {
      await openSpeaking(page, tag, options, size);
      // The button of the sidebar is the template's.
      await page.locator(".sidebar").getByRole("button", { name: "Quit", exact: true }).click();
      await expectWholeDialog(page, said.quit);
    });

    test(`the question about changing template is whole in ${said.language}${where}`, async ({ page }) => {
      await openSpeaking(page, tag, options, size);
      await emitTemplatePicked(page, "raid.yaml");
      await expectWholeDialog(page, said.question);
    });
  }

  test(`the error strip is whole in ${said.language}`, async ({ page }) => {
    await openSpeaking(page, tag, { failPress: { componentId: "volume_up", error: REFUSED } });
    await page.getByRole("button", { name: "Volume up" }).click();
    const strip = page.getByRole("alert");
    await expect(strip.locator("p")).toHaveText([said.strip, REFUSED]);
    expect(await cutTexts(strip)).toEqual([]);
  });

  test(`the card of a template that did not load is whole in ${said.language}`, async ({ page }) => {
    await openSpeaking(page, tag);
    await emitTemplateError(page, { name: "broken", message: UNREAD, original: null });
    const card = page.getByRole("alert");
    const [title, close] = said.card;
    await expect(card.locator("p")).toHaveText([title, UNREAD].map(asRead));
    await expect(card.getByRole("button")).toHaveText([close]);
    expect(await cutTexts(card)).toEqual([]);
  });
}

test("a text that ends in dots is found", async ({ page }) => {
  const reason = "A very long reason. ".repeat(40).trim();
  await openSpeaking(page, "en", { failPress: { componentId: "volume_up", error: reason } });
  await page.getByRole("button", { name: "Volume up" }).click();
  await expect(page.getByRole("alert")).toBeVisible();
  expect(await cutTexts(page.getByRole("alert"))).toEqual([reason]);
});

// --- The templates Plinth brings fit in each language ---

/** What a button says, once as it starts and once more for each state with its own: its label and its second line. */
type Faces = string[][];

/** A page with its texts in one language: the name of its folder and its own, if any, and its buttons by their id. */
type PageTexts = { folder: string | null; name: string | null; buttons: Record<string, Faces> };

/**
 * A template of `bundled-templates/`, as `tests/generated.rs` writes it: its pages by their view
 * key, in English, and what they say in each language, with the one Rust says it is drawn in.
 */
type BundledInLanguages = {
  pages: Record<string, PageDto>;
  sidebar: ComponentDto[];
  /** The theme of a template that is not drawn with the default one. */
  theme?: ThemeVars;
  texts: Record<string, { language: string | null; sidebar: Record<string, Faces>; pages: Record<string, PageTexts> }>;
};

const BUNDLED = bundledInLanguages as unknown as Record<string, BundledInLanguages>;

/** Those the Storybook shows as they are, which are drawn for a low touch screen. */
const REFERENCE = referenceInLanguages as unknown as Record<string, BundledInLanguages>;

/** Any icon: here only the room it takes counts. */
const SQUARE = `data:image/svg+xml;base64,${btoa(
  '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><rect width="24" height="24"/></svg>',
)}`;

/** `buttons` with what `texts` gives each for its face `face`, or its first one if it has fewer. */
const saying = (buttons: ComponentDto[], texts: Record<string, Faces>, face: number): ComponentDto[] =>
  buttons.map((button) => {
    const [label, sublabel] = texts[button.id][face] ?? texts[button.id][0];
    return { ...button, label: label ?? null, ...(sublabel !== undefined && { sublabel }) };
  });

/** Each page of `template` in the language `tag`, alone in its template, once per face of its buttons. */
function* pagesIn(template: BundledInLanguages, tag: string) {
  const { sidebar, language, pages } = template.texts[tag];
  for (const [key, { folder, name, buttons }] of Object.entries(pages)) {
    const { components } = template.pages[key];
    const faces = Math.max(...Object.values(buttons).map((all) => all.length));
    for (let face = 0; face < faces; face++) {
      const page = saying(components, buttons, face);
      const side = saying(template.sidebar, sidebar, face);
      const icons = [...page, ...side].flatMap(({ iconId, imageId }) => [iconId, imageId]);
      const images = Object.fromEntries(icons.filter((id) => id !== undefined).map((id) => [id, SQUARE]));
      const shared: FakeOptions = {
        sidebar: side,
        images,
        templateLanguage: language,
        ...(template.theme !== undefined && { theme: template.theme }),
      };
      const [deck, id] = key.split("/");
      const options: FakeOptions =
        folder === null
          ? { ...shared, pages: [page], pageIds: [id] }
          : {
              ...shared,
              pages: [[app("open_it", "Open it", "open_folder", 0, 0)]],
              opens: { open_it: deck },
              folders: [{ id: deck, name: folder, afterPress: "stay", pages: [page], pageIds: [id], pageNames: [name] }],
            };
      yield { key, face, folder, lines: page.map(({ label, sublabel }) => `${label ?? ""}${sublabel ?? ""}`), options };
    }
  }
}

/**
 * The words under `scope` that go on in another line. Only of the letters that are written with
 * spaces between words: Chinese, Japanese and Korean change line anywhere.
 */
function splitWords(scope: Locator): Promise<string[]> {
  return scope.evaluate((root) => {
    const split: string[] = [];
    const texts = document.createTreeWalker(root, NodeFilter.SHOW_TEXT);
    while (texts.nextNode()) {
      const text = texts.currentNode as Text;
      if (text.parentElement?.closest(".plinth-visually-hidden")) continue;
      for (const { 0: word, index } of text.data.matchAll(/[\p{Script=Latin}\p{Script=Cyrillic}\p{M}]+/gu)) {
        const range = document.createRange();
        // The box of a soft hyphen that is drawn counts as one of the letter after it.
        range.setStart(text, text.data[index - 1] === "\u00ad" ? index + 1 : index);
        range.setEnd(text, index + word.length);
        const lines = new Set([...range.getClientRects()].map(({ top }) => Math.round(top)));
        if (lines.size > 1) split.push(`${word} (${text.data})`);
      }
    }
    return split;
  });
}

/** The window, and the whole of a low touch screen. */
const PANEL_SIZES = [
  { width: 900, height: 300 },
  { width: 1920, height: 480 },
];

/** A Plinth in the language `tag` with its panel of `size`: the window, or the display of that size. */
async function openSized(page: Page, tag: string, size: { width: number; height: number }): Promise<void> {
  const display = { id: "touch", name: "touch", x: 0, y: 0, ...size, scale: 1, primary: true };
  const fullScreen = size.width !== 900;
  await page.setViewportSize(size);
  await installFakeBackend(page, {
    displays: [display],
    saved: { monitor: display.id, fullScreen },
    motion: "reduced",
    language: { offered: TEN_LANGUAGES, chosen: tag },
  });
  await page.goto(`/?lang=${tag}`);
  await expect(page.getByRole("button", { name: "Volume up" })).toBeVisible();
  const heard = async () =>
    (await calls(page)).filter(({ cmd }) => cmd === "plugin:event|listen").map(({ args }) => (args as { event: string }).event);
  await expect.poll(heard).toContain("panel-changed");
}

const buttonsOf = (page: Page) => page.locator(".page-slide .plinth-button");

const LOOKED_AT = [
  { whose: "the templates Plinth brings", templates: BUNDLED, sizes: PANEL_SIZES, views: 20 },
  { whose: "the templates of the Storybook", templates: REFERENCE, sizes: PANEL_SIZES.slice(1), views: 7 },
];

for (const { whose, templates, size, views } of LOOKED_AT.flatMap(({ sizes, ...rest }) => sizes.map((size) => ({ ...rest, size })))) {
  for (const { tag, name: language } of TEN_LANGUAGES) {
    test(`${whose} are whole in ${language} at ${size.width} × ${size.height}`, async ({ page }) => {
      test.slow();
      await openSized(page, tag, size);
      const faults: string[] = [];
      let seen = 0;
      for (const [name, template] of Object.entries(templates)) {
        if (template.texts[tag].language !== tag) faults.push(`${name} is not in ${tag}`);
        for (const { key, face, folder, lines, options } of pagesIn(template, tag)) {
          await emitPanelChanged(page, options);
          if (folder !== null) await page.getByRole("button", { name: "Open it", exact: true }).click();
          await expect.poll(() => viewKey(page)).toBe(key);
          await expect(buttonsOf(page)).toHaveText(lines);
          const place = `${name} ${key}${face > 0 ? ` (state ${face})` : ""}`;
          const panel = page.locator(".panel");
          for (const text of await cutTexts(panel)) faults.push(`${place}: cut: ${text}`);
          for (const word of await splitWords(panel)) faults.push(`${place}: split: ${word}`);
          seen += 1;
        }
      }
      expect(faults).toEqual([]);
      expect(seen).toBeGreaterThan(views);
    });
  }
}

test("a label cut after its second line, or a word that goes on in another, is found", async ({ page }) => {
  await openSized(page, "en", PANEL_SIZES[0]);
  const long = "Donaudampfschifffahrtsgesellschaftskapitän";
  const lines = "One line and another and one more that does not fit in the button at all";
  const row = [game("long", long, 0, 0), game("lines", lines, 0, 1), ...[2, 3, 4, 5, 6].map((col) => game(`k${col}`, "Map", 0, col))];
  await emitPanelChanged(page, { pages: [row] });
  await expect(buttonsOf(page)).toHaveCount(row.length);
  await expect(buttonsOf(page).first()).toHaveText(long);
  expect(await splitWords(page.locator(".panel"))).toContain(`${long} (${long})`);
  expect(await cutTexts(page.locator(".panel"))).toContain(lines);
});
