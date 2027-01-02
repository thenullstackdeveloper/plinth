// @ts-expect-error The project has no types of Node, and only what is read from the disk here needs them.
import { readFileSync } from "node:fs";

import { expect, test } from "@playwright/test";

// @ts-expect-error It is a script, with no types.
import { paceScript } from "../scripts/radar-pace.mjs";
import type { WidgetDto } from "../src/adapters/panelApi";
import { emitWidgets, installFakeBackend, keys, withWidget } from "./fakeBackend";
import { momentsOf } from "./moments";
import { CPU_46, CPU_91, RADAR } from "./radar";

const looks = { [RADAR]: readFileSync(new URL("../../plugins/performance-meter/looks/radar.svg", import.meta.url), "utf8") as string };

// What `measure-radars.mjs --paces` puts in the page to know what the radars would cost at another pace: it would measure
// another thing if the radars were not at that pace, or not all at once.
for (const each of [10, 0]) {
  test(`with its script every radar moves ${each} times each second, and all at once`, async ({ page }) => {
    const turning = (shown: WidgetDto): WidgetDto => ({ ...shown, parts: { ...shown.parts, turn: "4000ms" } });
    const two = [withWidget(keys("cpu", "CPU", 0, 0), turning(CPU_91)), withWidget(keys("ram", "RAM", 0, 1), turning(CPU_46))];
    await installFakeBackend(page, { motion: "always", movingPictures: "quality", pages: [two], looks });
    await page.addInitScript(paceScript(each));
    await page.goto("/");
    const levels = () => page.locator(".plinth-widget").evaluateAll((all) => all.map((one) => (one as HTMLElement).dataset.level));
    await expect.poll(levels).toEqual(["alarm", "ok"]);
    // One that changes meanwhile is put in step again by the page, which thinks of fifteen: once could be by chance.
    for (let time = 0; time < 7; time += 1) {
      await page.waitForTimeout(90);
      const isAlarm = time % 2 === 0;
      await emitWidgets(page, { ram: { widget: turning(isAlarm ? CPU_91 : CPU_46) } });
      await expect.poll(levels).toEqual(["alarm", isAlarm ? "alarm" : "ok"]);
      const late = await page.evaluate(
        (step) =>
          document
            .getAnimations()
            .filter((one) => one.effect?.getComputedTiming().iterations === Infinity)
            .map((one) => Number(one.startTime) / step)
            .filter((began) => Math.abs(began - Math.round(began)) > 1e-3),
        each === 0 ? 1 : 1000 / each,
      );
      expect(late, `out of step after the change ${time}`).toEqual([]);
    }

    const { moments, animations } = await momentsOf(page);
    expect(animations, "a trail, ten dots and an edge each, or nothing").toBe(each === 0 ? 0 : 24);
    expect(moments).toHaveLength(each);
    for (const [at, moment] of moments.entries()) expect(Math.abs(moment - (at * 1000) / each), `the change ${at}`).toBeLessThanOrEqual(1);
  });
}
