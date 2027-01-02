// @ts-expect-error The project has no types of Node, and only what is read from the disk here needs them.
import { readFileSync } from "node:fs";

import { expect, test } from "@playwright/test";

import type { WidgetDto } from "../src/adapters/panelApi";
import { emitWidgets, installFakeBackend, keys, withWidget } from "./fakeBackend";
import { momentsOf } from "./moments";
import { CPU_46, CPU_91, RADAR } from "./radar";

const looks = { [RADAR]: readFileSync(new URL("../../plugins/performance-meter/looks/radar.svg", import.meta.url), "utf8") as string };

// Each time something changes all of the panel is drawn again, so what moves does it at once: the trail, the dots and the
// edge of the alarm, of every radar, whenever each began. The pictures of a template are of fifteen frames a second.
for (const [movingPictures, each] of [["quality", 15], ["balanced", 10]] as const) {
  for (const ms of [1000, 1250, 2500, 4000, 20_000]) {
    test(`every radar moves ${each} times each second, and all at once: a turn of ${ms} ms, ${movingPictures}`, async ({ page }) => {
      const turning = (shown: WidgetDto): WidgetDto => ({ ...shown, parts: { ...shown.parts, turn: `${ms}ms` } });
      const two = [withWidget(keys("cpu", "CPU", 0, 0), turning(CPU_91)), withWidget(keys("ram", "RAM", 0, 1), turning(CPU_46))];
      await installFakeBackend(page, { motion: "always", movingPictures, pages: [two], looks });
      await page.goto("/");
      const levels = () => page.locator(".plinth-widget").evaluateAll((all) => all.map((one) => (one as HTMLElement).dataset.level));
      await expect.poll(levels).toEqual(["alarm", "ok"]);
      // The edge of the second begins when its alarm does, and not with the radars.
      await page.waitForTimeout(333);
      await emitWidgets(page, { ram: { widget: turning(CPU_91) } });
      await expect.poll(levels).toEqual(["alarm", "alarm"]);

      const { moments, animations } = await momentsOf(page);
      expect(animations, "a trail, ten dots and an edge each").toBe(24);
      expect(moments).toHaveLength(each);
      for (const [at, moment] of moments.entries()) expect(Math.abs(moment - (at * 1000) / each), `the change ${at}`).toBeLessThanOrEqual(1);
    });
  }
}
