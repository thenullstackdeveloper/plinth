import { expect, type Page, test } from "@playwright/test";

import type { ComponentDto } from "../../src/adapters/panelApi";
import defaultTheme from "../../src/testing/fixtures/themes/default.json" with { type: "json" };
import { game, installFakeBackend } from "../fakeBackend";
import { blankPoint, swipe } from "../gestures";

/** `markup` as Rust sends an SVG: `data:image/svg+xml;base64,…`. */
const svgUri = (markup: string) => `data:image/svg+xml;base64,${btoa(markup)}`;

/**
 * A night of soft lights that never stops moving, as large as the 900×300
 * window: circles that drift and breathe by SMIL, so what is behind the keys
 * changes on every frame and every blurred key is drawn again.
 */
const MOVING_BACKGROUND = svgUri(
  [
    '<svg xmlns="http://www.w3.org/2000/svg" width="900" height="300">',
    '<rect width="900" height="300" fill="#0b1020"/>',
    ...Array.from({ length: 12 }, (_, i) => {
      const [x, y, r] = [40 + i * 75, 60 + ((i * 97) % 200), 30 + ((i * 13) % 40)];
      const colour = ["#39e3ff", "#ff4d63", "#f2c14e", "#7cff9b"][i % 4];
      return [
        `<circle cx="${x}" cy="${y}" r="${r}" fill="${colour}" opacity="0.6">`,
        `<animate attributeName="cx" values="${x};${x + 60};${x}" dur="${3 + (i % 3)}s" repeatCount="indefinite"/>`,
        `<animate attributeName="r" values="${r};${r + 15};${r}" dur="${2 + (i % 4)}s" repeatCount="indefinite"/>`,
        "</circle>",
      ].join("");
    }),
    "</svg>",
  ].join(""),
);

/** A page of 3 × 6 keys of dark glass, its ids starting with `prefix`. */
function glassPage(prefix: string): ComponentDto[] {
  return Array.from({ length: 18 }, (_, i) => ({
    ...game(`${prefix}${i}`, `Key ${i + 1}`, Math.floor(i / 6), i % 6),
    style: { "--plinth-color-button-background-rest": "#0b102066" },
  }));
}

/** The 95th percentile of `values`, by the nearest rank. */
function p95(values: number[]): number {
  const sorted = [...values].sort((a, b) => a - b);
  return sorted[Math.max(0, Math.ceil(sorted.length * 0.95) - 1)];
}

/**
 * One pass with the blur at `blur`: two pages of glass keys over the moving
 * background, ten swipes back and forth between them, and the time between
 * the frames drawn meanwhile, from a `requestAnimationFrame` loop that only
 * notes the time of each one.
 */
async function pass(page: Page, blur: string): Promise<{ p95: number; frames: number }> {
  await installFakeBackend(page, {
    pages: [glassPage("a"), glassPage("b")],
    grid: { rows: 3, cols: 6, keySize: 80, mode: "fill" },
    images: { t1i0: MOVING_BACKGROUND },
    panelBackgroundId: "t1i0",
    theme: { ...defaultTheme.vars, "--plinth-size-button-backdrop-blur": blur },
  });
  await page.goto("/");
  await expect(page.getByRole("button", { name: "Key 1", exact: true })).toBeVisible();
  await expect(page.locator(".panel")).toHaveCSS("background-image", `url("${MOVING_BACKGROUND}")`);

  await page.evaluate(() => {
    const times: number[] = [];
    const w = window as unknown as { __perfTimes: number[]; __perfRunning: boolean };
    w.__perfTimes = times;
    w.__perfRunning = true;
    const tick = (now: number) => {
      times.push(now);
      if (w.__perfRunning) requestAnimationFrame(tick);
    };
    requestAnimationFrame(tick);
  });
  const from = await blankPoint(page);
  for (let i = 0; i < 10; i++) {
    // Forward on the even swipes, back on the odd ones.
    await swipe(page, from, i % 2 === 0 ? -300 : 300);
    // Long enough for the change of page, 200ms in the default theme, to end.
    await page.waitForTimeout(400);
  }
  const times = await page.evaluate(() => {
    const w = window as unknown as { __perfTimes: number[]; __perfRunning: boolean };
    w.__perfRunning = false;
    return w.__perfTimes;
  });
  const gaps = times.slice(1).map((t, i) => t - times[i]);
  return { p95: p95(gaps), frames: times.length };
}

test("the cost of the backdrop blur", async ({ context }) => {
  for (const blur of ["0px", "16px"]) {
    // A page of its own for each pass, so the fake backend is installed once.
    const page = await context.newPage();
    const { p95: slowest, frames } = await pass(page, blur);
    await page.close();
    console.log(`blur ${blur}: p95 ${slowest.toFixed(1)} ms over ${frames} frames`);
    expect(frames).toBeGreaterThanOrEqual(60);
  }
});
