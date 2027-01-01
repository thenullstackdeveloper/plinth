// @ts-expect-error The project has no types of Node, and only what is read from the disk here needs them.
import { readFileSync } from "node:fs";

import { expect, type Page, test } from "@playwright/test";

import type { WidgetDto } from "../src/adapters/panelApi";
import { DANGER_STYLE, emitWidgets, type FakeOptions, installFakeBackend, keys, withWidget } from "./fakeBackend";
import { CPU_46, CPU_74, CPU_91, dotsIn, RADAR } from "./radar";

const looks = { [RADAR]: readFileSync(new URL("../../plugins/performance-meter/looks/radar.svg", import.meta.url), "utf8") };

const key = (page: Page) => page.getByRole("button", { name: "CPU" });

/** Opens the panel with the radar, in the alarm, and waits for its nine dots. */
async function open(page: Page, options: FakeOptions) {
  await installFakeBackend(page, { ...options, pages: [[{ ...withWidget(keys("cpu", "CPU", 0, 0), CPU_91), style: DANGER_STYLE }]], looks });
  await page.goto("/");
  await expect.poll(() => key(page).evaluate(dotsIn).then((all) => all?.filter(({ seen }) => seen === "yes").length)).toBe(9);
}

/** How many things never end on the key: on itself, its edge among them, and in its drawing. */
const moving = (page: Page) =>
  key(page).evaluate((element) => {
    const root = [...element.querySelectorAll("*")].find((each) => each.shadowRoot !== null)!.shadowRoot!;
    const endless = (all: Animation[]) => all.filter((each) => each.effect?.getComputedTiming().iterations === Infinity).length;
    return { key: endless(element.getAnimations({ subtree: true })), drawing: endless(root.getAnimations()) };
  });

for (const [what, options] of [
  ["with less motion", { motion: "reduced" }],
  ["with the pictures still", { motion: "always", movingPictures: "performance" }],
] as const) {
  test(`the radar and the edge of its key are still ${what}`, async ({ page }) => {
    await open(page, options);
    expect(await moving(page)).toEqual({ key: 0, drawing: 0 });
  });
}

test("the radar and the edge of its key move when nothing says otherwise", async ({ page }) => {
  await open(page, { motion: "always" });
  expect(await moving(page)).toEqual({ key: 1, drawing: 11 });
});

test("each dot is brightest as the trail passes over it, one lit later too", async ({ page }) => {
  await installFakeBackend(page, { motion: "always", pages: [[withWidget(keys("cpu", "CPU", 0, 0), CPU_46)]], looks });
  await page.goto("/");
  await expect.poll(() => key(page).evaluate(dotsIn).then((all) => all?.filter(({ seen }) => seen === "yes").length)).toBe(4);
  // Not at the same moment of a turn as it began.
  await page.waitForTimeout(700);
  await emitWidgets(page, { cpu: { widget: CPU_74 } });
  await expect.poll(() => key(page).evaluate(dotsIn).then((all) => all?.filter(({ seen }) => seen === "yes").length)).toBe(7);

  const offs = await key(page).evaluate((element) => {
    const root = [...element.querySelectorAll("*")].find((each) => each.shadowRoot !== null)!.shadowRoot!;
    const all = root.getAnimations();
    all.forEach((each) => each.pause());
    // All by the same clock, from when each began.
    const began = all.map((each) => Number(each.timeline!.currentTime) - Number(each.currentTime));
    const first = Math.min(...began);
    const { width } = root.querySelector("svg")!.getBoundingClientRect();
    const middle = root.querySelector("svg")!.getBoundingClientRect();
    return [...root.querySelectorAll(".dot")].slice(0, 7).map((dot) => {
      const box = dot.getBoundingClientRect();
      const [x, y] = [box.x + box.width / 2 - middle.x - width / 2, box.y + box.height / 2 - middle.y - width / 2];
      const turn = ((Math.atan2(x, -y) / (2 * Math.PI) + 1) % 1) * 4000;
      const at = (ms: number) => {
        all.forEach((each, i) => (each.currentTime = ms - (began[i] - first)));
        return Number(getComputedStyle(dot.parentElement!).opacity);
      };
      // A turn later, when every one has begun; a little before it is at its dimmest, and a little after at its brightest.
      return [at(8000 + turn - 40) < 0.55, at(8000 + turn + 40) > 0.95];
    });
  });
  expect(offs).toEqual(Array.from({ length: 7 }, () => [true, true]));
});

for (const [what, size, grid] of [
  ["a wide key", { width: 1920, height: 480 }, undefined],
  ["a key little wider than it is tall", { width: 880, height: 240 }, undefined],
  ["a key as tall as it is wide", { width: 620, height: 300 }, undefined],
  ["a small fixed key", { width: 900, height: 300 }, { cols: 8, rows: 3, keySize: 80, mode: "fixed" }],
] as const) {
  test(`a hundred is read whole beside a long name: ${what}`, async ({ page }) => {
    await page.setViewportSize(size);
    const full: WidgetDto = { ...CPU_46, numbers: { ...CPU_46.numbers, fill: 100, points: 10 }, value: { text: "100", unit: "percent" } };
    const rest = Array.from({ length: 7 }, (_, i) => keys(`k${i}`, `K${i}`, Math.floor((i + 1) / 4), (i + 1) % 4));
    await installFakeBackend(page, { pages: [[withWidget(keys("cpu", "CPU Speicherauslastung", 0, 0), full), ...rest]], looks, grid });
    await page.goto("/");
    await expect.poll(() => key(page).evaluate(dotsIn).then((all) => all?.length)).toBe(10);
    const wrong = await key(page).evaluate((element) => {
      const text = element.querySelector(".plinth-button__value")!;
      const range = document.createRange();
      range.selectNodeContents(text);
      const [value, whole] = [range.getBoundingClientRect(), element.getBoundingClientRect()];
      const drawing = [...element.querySelectorAll("*")].find((each) => each.shadowRoot !== null)!.getBoundingClientRect();
      const isOver = value.left < drawing.right && value.right > drawing.left && value.top < drawing.bottom && value.bottom > drawing.top;
      return { isOut: value.left < whole.left || value.right > whole.right || value.bottom > whole.bottom, isOver, text: text.textContent };
    });
    expect(wrong).toEqual({ isOut: false, isOver: false, text: "100%" });
  });
}

test("a brain that has said nothing leaves the radar empty", async ({ page }) => {
  // So it is before the first reading, and when it fails: there is a drawing, and no number for it.
  const silent: WidgetDto = { ...CPU_46, numbers: {}, value: null };
  await installFakeBackend(page, { pages: [[withWidget(keys("cpu", "CPU", 0, 0), silent)]], looks });
  await page.goto("/");
  await expect.poll(() => key(page).evaluate(dotsIn).then((all) => all?.map(({ seen }) => seen))).toEqual(Array(10).fill("no"));
  await expect(key(page)).toContainText("\u2013");
});
