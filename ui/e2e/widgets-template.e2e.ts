// @ts-expect-error The project has no types of Node, and only what is read from the disk here needs them.
import { readFileSync } from "node:fs";

import { expect, type Locator, type Page, test } from "@playwright/test";

import type { ComponentDto } from "../src/adapters/panelApi";
import fixture from "../src/testing/fixtures/template-widgets.json" with { type: "json" };
import { emitWidgets, installFakeBackend } from "./fakeBackend";
import { dotsIn, turnIn } from "./radar";

/**
 * What a template changes of Performance Meter, as it is painted. Each key is the one Rust sends for a template folder with
 * its `widget.yaml`, with the real card and the real brain: `tests/template_widgets.rs` of `plinth-tauri` writes it, and
 * says what the template has. The colours here are those of that file, and each is far from every other.
 */

type Level = "ok" | "warn" | "alarm";
const LEVELS = ["ok", "warn", "alarm"] as const;
type Keys = Record<Level, ComponentDto[]>;

/** The keys of `of` in each level, and the images they have. */
const keysOf = (of: keyof typeof fixture) => ({
  levels: fixture[of].levels as unknown as Keys,
  images: fixture[of].images as Record<string, string>,
});

const LOOKS = ["radar", "gauge", "bar"] as const;

const looks = () =>
  Object.fromEntries(
    LOOKS.map((look) => [`performance-meter/${look}`, readFileSync(new URL(`../../plugins/performance-meter/looks/${look}.svg`, import.meta.url), "utf8") as string]),
  );

const key = (page: Page, place: number) => page.getByRole("button", { name: `B${place}` }).or(page.getByRole("meter", { name: `B${place}` }));

/** Opens the panel with the three meters of `of`, calm. */
async function open(page: Page, of: keyof typeof fixture) {
  const { levels, images } = keysOf(of);
  await installFakeBackend(page, { pages: [levels.ok], images, looks: looks() });
  await page.goto("/");
  await saying(page, "ok");
}

/** Waits until every drawing has been told that its level is `level`. */
async function saying(page: Page, level: Level) {
  for (const place of LOOKS.keys()) {
    const told = () =>
      key(page, place).evaluate((element) => {
        const host = [...element.querySelectorAll<HTMLElement>("*")].find((each) => each.shadowRoot !== null);
        return host?.shadowRoot?.querySelector("svg") ? host.dataset.level : undefined;
      });
    await expect.poll(told).toBe(level);
  }
}

/** Gives the three what they have in `level`, and waits for it. */
async function go(page: Page, of: keyof typeof fixture, level: Level) {
  const readings = keysOf(of).levels[level].map(({ id, widget, style, imageId }) => [id, { widget: widget!, style: style ?? {}, imageId }] as const);
  await emitWidgets(page, Object.fromEntries(readings));
  await saying(page, level);
}

/** `#rrggbb` as the page says it. */
const rgb = (hex: string) => `rgb(${[1, 3, 5].map((at) => parseInt(hex.slice(at, at + 2), 16)).join(", ")})`;

/**
 * How many pixels of `target` are of each of `colours`, as it is painted with what moves at its end. Two of them are the
 * same when no channel is more than a little apart.
 */
async function pixelsOf(target: Locator, colours: string[]): Promise<number[]> {
  const png = (await target.screenshot({ animations: "disabled" })).toString("base64");
  return target.page().evaluate(
    async ([base64, all]: readonly [string, string[]]) => {
      const image = new Image();
      image.src = `data:image/png;base64,${base64}`;
      await image.decode();
      const canvas = document.createElement("canvas");
      [canvas.width, canvas.height] = [image.width, image.height];
      const context = canvas.getContext("2d")!;
      context.drawImage(image, 0, 0);
      const { data } = context.getImageData(0, 0, canvas.width, canvas.height);
      return all.map((hex) => {
        const of = [1, 3, 5].map((at) => parseInt(hex.slice(at, at + 2), 16));
        let count = 0;
        for (let i = 0; i < data.length; i += 4) if (of.every((value, channel) => Math.abs(value - data[i + channel]) <= 6)) count += 1;
        return count;
      });
    },
    [png, colours] as const,
  );
}

/** The colours of what fills the gauge and the bar, and those of the key of each, by their levels. */
const FILLS = {
  gauge: { ok: "#00c0ff", warn: "#ffffff", alarm: "#80ff00" },
  bar: { ok: "#c000ff", warn: "#00ffc0", alarm: "#ffff00" },
} as const;
const OF_THE_KEY = {
  radar: { warn: null, alarm: ["#5e1409", "#ffe0d0", "#ff8800"] },
  gauge: { warn: ["#605000", "#ffff00", "#c0a000"], alarm: ["#300000", "#ffd0d0", "#ff0000"] },
  bar: { warn: ["#004040", "#ffffff", "#00c0c0"], alarm: ["#200020", "#ffc0ff", "#ff00c0"] },
} as const;

test("the radar has the colours and the speed of the template", async ({ page }) => {
  await open(page, "colours");
  const radar = key(page, 0);
  const lit = async () => ((await radar.evaluate(dotsIn)) ?? []).filter((dot) => dot.seen === "yes").map((dot) => `rgb(${dot.colour.join(", ")})`);
  const [signal, alarm, mark] = ["#2060ff", "#ffc000", "#ff00ff"].map(rgb);
  await expect.poll(lit).toEqual([signal, signal]);
  const turn = await radar.evaluate(turnIn);
  expect(turn).toMatchObject({ iterations: Infinity, state: "running" });
  // What the template says, 2.5 seconds, in a whole number of steps: there are fifteen each second.
  expect(turn?.duration).toBeCloseTo((38 * 1000) / 15, 3);
  await go(page, "colours", "warn");
  await expect.poll(lit).toEqual([signal, signal, mark]);
  await go(page, "colours", "alarm");
  await expect.poll(lit).toEqual(Array(9).fill(alarm));
});

test("the gauge and the bar are filled with the colours of the template", async ({ page }) => {
  await open(page, "colours");
  for (const level of LEVELS) {
    if (level !== "ok") await go(page, "colours", level);
    for (const [place, look] of [[1, "gauge"], [2, "bar"]] as const) {
      // Not by its texts, which may be of the same colour: only the drawing.
      const drawing = key(page, place).locator("svg");
      const all = [FILLS[look].ok, FILLS[look].warn, FILLS[look].alarm];
      await expect.poll(async () => (await pixelsOf(drawing, [FILLS[look][level]]))[0], `${look}, ${level}`).toBeGreaterThan(40);
      const seen = await pixelsOf(drawing, all);
      LEVELS.forEach((other, i) => {
        // The lines of the limits are white in some: a few pixels, and not what fills it.
        if (other !== level) expect(seen[i], `${look} in ${level} has nothing of ${other}`).toBeLessThan(seen[LEVELS.indexOf(level)] / 2);
      });
    }
  }
});

test("each key has the colours of the template for its level, and only then", async ({ page }) => {
  await open(page, "colours");
  const colours = (place: number) =>
    key(page, place).evaluate((element) => {
      const { backgroundColor, borderTopColor } = getComputedStyle(element);
      return [backgroundColor, getComputedStyle(element.querySelector(".plinth-button__label")!).color, borderTopColor];
    });
  const calm = [await colours(0), await colours(1), await colours(2)];
  for (const level of ["warn", "alarm", "ok"] as const) {
    await go(page, "colours", level);
    for (const [place, look] of LOOKS.entries()) {
      const own = level === "ok" ? null : OF_THE_KEY[look][level];
      await expect.poll(() => colours(place), `${look}, ${level}`).toEqual(own === null ? calm[place] : own.map(rgb));
    }
  }
});

test("each key has the picture of the template for its level, and none over the colour of one that changes it", async ({ page }) => {
  await open(page, "pictures");
  // The last is the key of a warning in the default theme.
  const [glass, alarm, amber] = ["#2040c0", "#604080", "#49331d"];
  for (const level of ["ok", "warn", "alarm", "ok"] as const) {
    await go(page, "pictures", level);
    for (const [place, look] of LOOKS.entries()) {
      const box = (await key(page, place).boundingBox())!;
      const share = async () => (await pixelsOf(key(page, place), [glass, alarm, amber])).map((count) => count / (box.width * box.height) > 0.3);
      // The warning of the radar does not change its key.
      const isAmber = level === "warn" && look !== "radar";
      await expect.poll(share, `${look}, ${level}`).toEqual([level !== "alarm" && !isAmber, level === "alarm", isAmber]);
    }
  }
});
