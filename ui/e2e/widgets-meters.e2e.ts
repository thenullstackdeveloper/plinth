// @ts-expect-error The project has no types of Node, and only what is read from the disk here needs them.
import { existsSync, readFileSync } from "node:fs";

import { expect, type Page, test } from "@playwright/test";

import type { ThemeVars, WidgetDto } from "../src/adapters/panelApi";
import defaultTheme from "../src/testing/fixtures/themes/default.json" with { type: "json" };
import { DANGER_STYLE, emitWidgets, type FakeOptions, installFakeBackend, keys, withWidget } from "./fakeBackend";
import { FOOT, footRoom } from "./footRoom";
import { BAR, FILLS, GAUGE, inGigabytes, meterAt, placeIn, unfitIn } from "./meters";
import { CPU_46, CPU_91, dotsIn, RADAR, radarSaying } from "./radar";

/** The drawings `looks` of Plinth, from the files the program brings. */
function looksOfPlinth(...looks: string[]): Record<string, string> {
  return Object.fromEntries(
    looks.map((look) => {
      const [plugin, name] = look.split("/");
      const file = new URL(`../../plugins/${plugin}/looks/${name}.svg`, import.meta.url);
      expect(existsSync(file), `plugins/${plugin}/looks/${name}.svg is there`).toBe(true);
      return [look, readFileSync(file, "utf8")];
    }),
  );
}

/** Of a key: dark, with its texts, and so the lines of its limits, in a colour nothing else has. */
const STYLE: ThemeVars = {
  "--plinth-color-button-background-rest": "#101010",
  "--plinth-color-button-text-rest": "#ff00ff",
  "--plinth-color-button-border": "#404040",
};
const LINE = "#ff00ff";

const key = (page: Page, name = "CPU") => page.getByRole("button", { name });

/** Opens the panel with only the key `CPU`, which says `shown`. */
async function open(page: Page, shown: WidgetDto, options: FakeOptions = {}) {
  await installFakeBackend(page, { pages: [[{ ...withWidget(keys("cpu", "CPU", 0, 0), shown), style: STYLE }]], looks: looksOfPlinth(shown.look), ...options });
  await page.goto("/");
  await saying(page, shown);
}

/** Waits until the drawing of the key `name` has been told what `shown` says. */
async function saying(page: Page, shown: WidgetDto, name = "CPU") {
  const told = () =>
    key(page, name).evaluate((element) => {
      const host = [...element.querySelectorAll<HTMLElement>("*")].find((each) => each.shadowRoot !== null);
      return host?.shadowRoot?.querySelector("svg") ? [host.dataset.level, host.dataset.fill, host.dataset.warn, host.dataset.alarm] : null;
    });
  const { fill, warn, alarm } = shown.numbers;
  await expect.poll(told).toEqual([shown.level, fill, warn, alarm].map((each) => (each === undefined ? undefined : String(each))));
}

/** Gives the key what its widget says now, and waits for it. */
async function say(page: Page, shown: WidgetDto) {
  await emitWidgets(page, { cpu: { widget: shown, style: STYLE } });
  await saying(page, shown);
}

/**
 * What is painted of the drawing of a key, pixel by pixel and with what moves at its end: `F` what is full, `L` a line,
 * `T` what is empty, which is paler, and a space where the key is seen.
 */
type Painted = {
  rows: string[];
  width: number;
  height: number;
  /** How many pixels are of the colour of what is full, and not only near it. */
  own: number;
};

async function paintedOf(page: Page, full: string, name = "CPU"): Promise<Painted> {
  const box = await key(page, name).evaluate((element) => {
    const host = [...element.querySelectorAll("*")].find((each) => each.shadowRoot !== null)!;
    const { x, y, width, height } = host.shadowRoot!.querySelector("svg")!.getBoundingClientRect();
    return { x: Math.round(x), y: Math.round(y), width: Math.round(width), height: Math.round(height) };
  });
  const png = (await page.screenshot({ animations: "disabled", clip: box })).toString("base64");
  const { rows, own } = await page.evaluate(
    async ([base64, full, line, ground]) => {
      const image = new Image();
      image.src = `data:image/png;base64,${base64}`;
      await image.decode();
      const canvas = document.createElement("canvas");
      [canvas.width, canvas.height] = [image.width, image.height];
      const context = canvas.getContext("2d")!;
      context.drawImage(image, 0, 0);
      const of = (hex: string) => [1, 3, 5].map((at) => parseInt(hex.slice(at, at + 2), 16));
      const [f, l, g] = [full, line, ground].map(of);
      const apart = (a: number[], b: number[]) => Math.hypot(...a.map((each, i) => each - b[i]));
      const { data } = context.getImageData(0, 0, canvas.width, canvas.height);
      let own = 0;
      const rows = Array.from({ length: canvas.height }, (_, y) =>
        Array.from({ length: canvas.width }, (_, x) => {
          const at = (y * canvas.width + x) * 4;
          const colour = [data[at], data[at + 1], data[at + 2]];
          const [toFull, toLine, toGround] = [apart(colour, f), apart(colour, l), apart(colour, g)];
          if (toFull < 16) own += 1;
          // Half of the way and more: the edge of a figure is between the two.
          if (toFull < toGround && toFull < toLine) return "F";
          if (toLine < toGround && toLine < toFull) return "L";
          return toGround > 12 ? "T" : " ";
        }).join(""),
      );
      return { rows, own };
    },
    [png, full, LINE, "#101010"] as const,
  );
  return { rows, own, width: box.width, height: box.height };
}

const all = ({ rows }: Painted, what: string) => rows.flatMap((row, y) => [...row].flatMap((each, x) => (each === what ? [{ x, y }] : [])));

/** At which percents of the arc of a gauge there is some of `what`, in halves: over 100 is what the arc leaves open. */
function aroundIn({ rows, width, height }: Painted, what: string): number[] {
  const radius = Math.min(width, height) / 2;
  return Array.from({ length: 266 }, (_, i) => i / 2).filter((percent) => {
    const turn = ((percent * 2.7 - 135) * Math.PI) / 180;
    for (let r = radius * 0.3; r < radius * 1.4; r += 0.5) {
      const [x, y] = [width / 2 + r * Math.sin(turn), height / 2 - r * Math.cos(turn)];
      if (rows[Math.floor(y)]?.[Math.floor(x)] === what) return true;
    }
    return false;
  });
}

/** At which percents of a bar, whose empty one is `empty`, there is some of `what`: on its middle line for what is full. */
function alongIn(painted: Painted, empty: Painted, what: "F" | "L"): number[] {
  const hole = [...all(empty, "T"), ...all(empty, "L")];
  const tees = all(empty, "T");
  const [left, right] = [Math.min(...tees.map(({ x }) => x)), Math.max(...hole.map(({ x }) => x)) + 1];
  const middle = Math.round((Math.min(...tees.map(({ y }) => y)) + Math.max(...tees.map(({ y }) => y))) / 2);
  const columns = new Set(all(painted, what).filter(({ y }) => what === "L" || y === middle).map(({ x }) => x));
  return [...columns].sort((a, b) => a - b).map((x) => ((x + 0.5 - left) / (right - left)) * 100);
}

const range = (from: number, to: number) => (each: number) => each >= from && each <= to;

test.describe("the gauge", () => {
  test("is as full as its percent says, and no more", async ({ page }) => {
    await open(page, meterAt(GAUGE, 0));
    const empty = await paintedOf(page, FILLS.ok);
    expect(all(empty, "F"), "not a drop at zero").toEqual([]);
    // What is empty is seen all the way, and only there.
    expect(aroundIn(empty, "T").filter(range(0, 100)).length).toBeGreaterThan(190);
    expect(aroundIn(empty, "T").filter(range(104, 129))).toEqual([]);
    const hole = new Set([...all(empty, "T"), ...all(empty, "L")].map(({ x, y }) => `${x},${y}`));

    const sizes: number[] = [];
    const ends: number[] = [];
    for (const percent of [1, 46, 99, 100]) {
      // The limits at the end, so that all of them are of one colour.
      const shown = { ...meterAt(GAUGE, percent, [70, 80]), level: "ok" as const };
      await say(page, shown);
      const painted = await paintedOf(page, FILLS.ok);
      const full = aroundIn(painted, "F");
      const inside = Array.from({ length: 2 * Math.max(0, percent - 1) + 1 }, (_, i) => i / 2);
      expect(inside.filter((each) => !full.includes(each)), `all that is under ${percent} is full`).toEqual([]);
      ends.push(Math.max(...full.filter(range(0, 128))));
      // An end that is round goes a little further.
      expect(full.filter(range(percent + 4.5, 128)), `nothing over ${percent} is`).toEqual([]);
      const out = all(painted, "F").filter(({ x, y }) => ![-1, 0, 1].some((a) => [-1, 0, 1].some((b) => hole.has(`${x + a},${y + b}`))));
      expect(out, `at ${percent} nothing goes out of its place`).toEqual([]);
      sizes.push(all(painted, "F").length);
    }
    // And as much further in all of them, so from one to another it goes what the percents do.
    [46, 99, 100].forEach((percent, i) => expect(Math.abs(ends[i + 1] - ends[0] - (percent - 1)), `from 1 to ${percent}`).toBeLessThanOrEqual(1));
    const [one, half, nearly, whole] = sizes;
    expect(one).toBeGreaterThan(0);
    expect(nearly, "99 is not 100").toBeLessThan(whole);
    expect(half / whole).toBeGreaterThan(0.43);
    expect(half / whole).toBeLessThan(0.52);
  });

  for (const [warn, alarm] of [[70, 80], [30, 40], [85, 95], [10, 100]] as const) {
    test(`has its two lines at ${warn} and at ${alarm}, full or not`, async ({ page }) => {
      await open(page, meterAt(GAUGE, 0, [warn, alarm]));
      for (const percent of [0, 99]) {
        const shown = { ...meterAt(GAUGE, percent, [warn, alarm]), level: "ok" as const };
        await say(page, shown);
        const lines = aroundIn(await paintedOf(page, FILLS.ok), "L");
        for (const limit of [warn, alarm]) expect(lines.some(range(limit - 0.5, limit + 0.5)), `one at ${limit}, with ${percent}`).toBe(true);
        expect(lines.filter((each) => ![warn, alarm].some((limit) => Math.abs(each - limit) <= 2)), `and no other, with ${percent}`).toEqual([]);
      }
    });
  }
});

test.describe("the bar", () => {
  test("is as full as its percent says, and no more", async ({ page }) => {
    await open(page, meterAt(BAR, 0));
    const empty = await paintedOf(page, FILLS.ok);
    expect(all(empty, "F"), "not a drop at zero").toEqual([]);
    const hole = new Set([...all(empty, "T"), ...all(empty, "L")].map(({ x, y }) => `${x},${y}`));
    expect(hole.size).toBeGreaterThan(0);

    for (const percent of [1, 46, 99, 100]) {
      const shown = { ...meterAt(BAR, percent), level: "ok" as const };
      await say(page, shown);
      const painted = await paintedOf(page, FILLS.ok);
      const full = alongIn(painted, empty, "F");
      const lines = alongIn(painted, empty, "L");
      expect(full[0], `at ${percent} it begins at its side`).toBeLessThan(0.6);
      expect(full.at(-1), `how far it goes at ${percent}`).toBeGreaterThan(percent - 0.5);
      expect(full.at(-1), `how far it goes at ${percent}`).toBeLessThan(percent + 0.3);
      // Without a gap, but for its lines.
      const gaps = full.slice(1).filter((each, i) => each - full[i] > 0.5 && !lines.some(range(full[i], each)));
      expect(gaps).toEqual([]);
      const out = all(painted, "F").filter(({ x, y }) => ![-1, 0, 1].some((a) => [-1, 0, 1].some((b) => hole.has(`${x + a},${y + b}`))));
      expect(out, `at ${percent} nothing goes out of its place, nor of its round corners`).toEqual([]);
    }
  });

  for (const [warn, alarm] of [[70, 80], [30, 40], [85, 95], [10, 100]] as const) {
    test(`has its two lines at ${warn} and at ${alarm}, full or not`, async ({ page }) => {
      // Where it begins and ends, with no line near its sides.
      await open(page, meterAt(BAR, 0, [40, 60]));
      const empty = await paintedOf(page, FILLS.ok);
      for (const percent of [0, 99]) {
        const shown = { ...meterAt(BAR, percent, [warn, alarm]), level: "ok" as const };
        await say(page, shown);
        const lines = alongIn(await paintedOf(page, FILLS.ok), empty, "L");
        for (const limit of [warn, alarm]) expect(lines.some(range(limit - 1, limit + 1)), `one at ${limit}, with ${percent}`).toBe(true);
        expect(lines.filter((each) => ![warn, alarm].some((limit) => Math.abs(each - limit) <= 1)), `and no other, with ${percent}`).toEqual([]);
      }
    });
  }
});

for (const look of [GAUGE, BAR] as const) {
  const name = look.split("/")[1];

  test(`the ${name} takes the colour of each level`, async ({ page }) => {
    await open(page, meterAt(look, 46));
    for (const [percent, level] of [[46, "ok"], [74, "warn"], [91, "alarm"], [46, "ok"]] as const) {
      await say(page, meterAt(look, percent));
      for (const each of ["ok", "warn", "alarm"] as const) {
        const { own } = await paintedOf(page, FILLS[each]);
        if (each === level) expect(own, `of ${each} at ${percent}`).toBeGreaterThan(50);
        else expect(own, `of ${each} at ${percent}`).toBe(0);
      }
    }
  });

  test(`the edge of a key with a ${name} does not beat in the alarm`, async ({ page }) => {
    await installFakeBackend(page, { pages: [[{ ...withWidget(keys("cpu", "CPU", 0, 0), meterAt(look, 91)), style: DANGER_STYLE }]], looks: looksOfPlinth(look), motion: "always" });
    await page.goto("/");
    await saying(page, meterAt(look, 91));
    expect(await moving(page)).toEqual({ key: 0, drawing: 0 });
  });

  test(`the ${name} is empty with a dash, and never a zero, when there is no reading`, async ({ page }) => {
    await open(page, meterAt(look, 46));
    expect(all(await paintedOf(page, FILLS.ok), "F").length).toBeGreaterThan(50);
    // Nor before the first one, or when its brain fails: then it is told no number.
    for (const shown of [meterAt(look, null), { ...meterAt(look, null), numbers: {} }]) {
      await say(page, shown);
      const painted = await paintedOf(page, FILLS.ok);
      expect(all(painted, "F")).toEqual([]);
      expect(all(painted, "T").length, "the empty drawing is there").toBeGreaterThan(50);
      const read = await key(page).innerText();
      expect(read).toContain("\u2013");
      expect(read).not.toMatch(/\d|%/);
    }
  });

  for (const [what, options, media] of [
    ["with less motion", { motion: "reduced" }, null],
    ["with less motion in the system", { motion: "system" }, "reduce"],
    ["with the pictures still", { motion: "always", movingPictures: "performance" }, null],
  ] as const) {
    test(`the ${name} changes at once ${what}`, async ({ page }) => {
      await page.emulateMedia({ reducedMotion: media });
      await open(page, meterAt(look, 46), options);
      expect(await slowest(page)).toBe(0);
    });
  }

  test(`the ${name} goes to its new percent in a moment when nothing says otherwise`, async ({ page }) => {
    await open(page, meterAt(look, 46), { motion: "always" });
    const ms = await slowest(page);
    expect(ms).toBeGreaterThan(0);
    expect(ms).toBeLessThanOrEqual(400);
    expect(await moving(page)).toEqual({ key: 0, drawing: 0 });
  });
}

/** How long what changes in the drawing takes, in milliseconds: the most of all of it. */
const slowest = (page: Page) =>
  key(page).evaluate((element) => {
    const root = [...element.querySelectorAll("*")].find((each) => each.shadowRoot !== null)!.shadowRoot!;
    const seconds = [...root.querySelectorAll("svg *")].flatMap((each) => getComputedStyle(each).transitionDuration.split(",").map(parseFloat));
    return Math.max(0, ...seconds.filter((each) => !Number.isNaN(each))) * 1000;
  });

/** How many things never end on the key, and in its drawing. */
const moving = (page: Page) =>
  key(page).evaluate((element) => {
    const root = [...element.querySelectorAll("*")].find((each) => each.shadowRoot !== null)!.shadowRoot!;
    const endless = (all: Animation[]) => all.filter((each) => each.effect?.getComputedTiming().iterations === Infinity).length;
    return { key: endless(element.getAnimations({ subtree: true })), drawing: endless(root.getAnimations()) };
  });

/** The themes of Plinth, as Rust sends their colours and those of each tone. */
const THEMES = ["default", "arte", "continuo", "cristal", "mosaico", "neon"].map((name) => {
  const file = new URL(`../src/testing/fixtures/themes/${name}.json`, import.meta.url);
  return { name, ...(JSON.parse(readFileSync(file, "utf8")) as { vars: ThemeVars; tones: Record<string, ThemeVars> }) };
});

/**
 * The least contrast of the line at each of `limits` with what is at each side of it, as they are painted: along the
 * middle of a bar, or round a gauge, inside its arc.
 */
async function toldOnEachSide(page: Page, look: string, limits: readonly number[]): Promise<number[]> {
  const box = await key(page).evaluate((element) => {
    const host = [...element.querySelectorAll("*")].find((each) => each.shadowRoot !== null)!;
    const { x, y, width, height } = host.shadowRoot!.querySelector("svg")!.getBoundingClientRect();
    return { x, y, width, height };
  });
  const png = (await page.screenshot({ animations: "disabled" })).toString("base64");
  return page.evaluate(
    async ([base64, box, isBar, limits]) => {
      const image = new Image();
      image.src = `data:image/png;base64,${base64}`;
      await image.decode();
      const canvas = document.createElement("canvas");
      [canvas.width, canvas.height] = [image.width, image.height];
      const context = canvas.getContext("2d")!;
      context.drawImage(image, 0, 0);
      const light = (percent: number) => {
        const turn = ((percent * 2.7 - 135) * Math.PI) / 180;
        const radius = box.width * 0.435;
        const x = isBar ? box.x + (box.width * percent) / 100 : box.x + box.width / 2 + radius * Math.sin(turn);
        const y = isBar ? box.y + box.height / 2 : box.y + box.height / 2 - radius * Math.cos(turn);
        const [r, g, b] = [...context.getImageData(Math.floor(x), Math.floor(y), 1, 1).data].map((each) => {
          const part = each / 255;
          return part <= 0.04045 ? part / 12.92 : ((part + 0.055) / 1.055) ** 2.4;
        });
        return 0.2126 * r + 0.7152 * g + 0.0722 * b;
      };
      const contrast = (a: number, b: number) => (Math.max(a, b) + 0.05) / (Math.min(a, b) + 0.05);
      return limits.map((limit: number) => {
        const line = light(limit);
        // The one most unlike the line in the little there is beside it.
        const side = (way: number) => Math.max(...Array.from({ length: 16 }, (_, i) => contrast(line, light(limit + (way * (i + 1)) / 4))));
        return Math.round(Math.min(side(-1), side(1)) * 100) / 100;
      });
    },
    [png, box, look === BAR, limits] as const,
  );
}

for (const look of [GAUGE, BAR] as const) {
  for (const { name, vars, tones } of THEMES) {
    test(`the lines of the ${look.split("/")[1]} are seen over what is full, in the theme ${name}`, async ({ page }) => {
      // As wide as those of a panel of 1920 by 480.
      await page.setViewportSize({ width: 216 + 128 + 16, height: 107 + 16 });
      const icon = "--plinth-color-button-icon-rest";
      const parts = { fill: vars[icon], fill_warn: tones.warning[icon], fill_alarm: tones.danger[icon] } as Record<string, string>;
      const warned = { ...meterAt(look, 79), parts };
      await installFakeBackend(page, { pages: [[{ ...withWidget(keys("cpu", "CPU", 0, 0), warned), style: tones.warning }]], looks: looksOfPlinth(look), theme: vars });
      await page.goto("/");
      await saying(page, warned);
      const alarmed = { ...meterAt(look, 99), parts };
      const least = await toldOnEachSide(page, look, [70]);
      await emitWidgets(page, { cpu: { widget: alarmed, style: tones.danger } });
      await saying(page, alarmed);
      least.push(...(await toldOnEachSide(page, look, [70, 80])));
      for (const each of least) expect(each, `each of ${least.join(", ")}`).toBeGreaterThanOrEqual(3);
    });
  }
}

test("the edge of a key beats only if its widget says so", async ({ page }) => {
  await installFakeBackend(page, {
    motion: "always",
    pages: [[withWidget(keys("cpu", "CPU", 0, 0), { ...CPU_91, beats: false })]],
    looks: looksOfPlinth(RADAR),
  });
  await page.goto("/");
  await saying(page, CPU_91);
  expect((await moving(page)).key).toBe(0);
  await emitWidgets(page, { cpu: { widget: CPU_91 } });
  await expect.poll(async () => (await moving(page)).key).toBe(1);
  await emitWidgets(page, { cpu: { widget: { ...CPU_46, beats: true } } });
  await expect.poll(async () => (await moving(page)).key).toBe(0);
});

for (const [what, options, media] of [
  ["with less motion", { motion: "reduced" }, null],
  ["with less motion in the system", { motion: "system" }, "reduce"],
  ["with the pictures still", { motion: "always", movingPictures: "performance" }, null],
] as const) {
  test(`the radar keeps all its dots, whole, ${what}`, async ({ page }) => {
    await page.emulateMedia({ reducedMotion: media });
    await installFakeBackend(page, { ...options, pages: [[withWidget(keys("cpu", "CPU", 0, 0), CPU_91)]], looks: looksOfPlinth(RADAR) });
    await page.goto("/");
    await saying(page, CPU_91);
    await expect.poll(() => key(page).evaluate(dotsIn).then((dots) => dots?.map(({ seen }) => seen))).toEqual([...Array(9).fill("yes"), "no"]);
    expect(await moving(page)).toEqual({ key: 0, drawing: 0 });
    // Not caught half way through its fading.
    const opacities = await key(page).evaluate((element) => {
      const root = [...element.querySelectorAll("*")].find((each) => each.shadowRoot !== null)!.shadowRoot!;
      return [...root.querySelectorAll(".dot")].slice(0, 9).map((dot) => {
        let opacity = 1;
        for (let each: Element | null = dot; each !== null; each = each.parentElement) opacity *= Number(getComputedStyle(each).opacity);
        return opacity;
      });
    });
    expect(opacities).toEqual(Array(9).fill(1));
  });
}

for (const ms of [4000, 20_000]) {
  test(`with the pictures slowed the radar goes in ten steps each second, with a turn of ${ms / 1000} seconds`, async ({ page }) => {
    const shown = { ...CPU_91, parts: { ...CPU_91.parts, turn: `${ms}ms` } };
    await installFakeBackend(page, { motion: "always", movingPictures: "balanced", pages: [[withWidget(keys("cpu", "CPU", 0, 0), shown)]], looks: looksOfPlinth(RADAR) });
    await page.goto("/");
    await saying(page, shown);
    // Each moment of two seconds is looked at, and none is waited for.
    const seen = await key(page).evaluate((element) => {
      const root = [...element.querySelectorAll("*")].find((each) => each.shadowRoot !== null)!.shadowRoot!;
      const every = root.getAnimations();
      every.forEach((each) => each.pause());
      const sweep = root.querySelector(".sweep")!;
      const [turn] = sweep.getAnimations();
      const dots = [...root.querySelectorAll(".dot")].slice(0, 9);
      const opacityOf = (dot: Element) => {
        let opacity = 1;
        for (let each: Element | null = dot; each !== null; each = each.parentElement) opacity *= Number(getComputedStyle(each).opacity);
        return opacity;
      };
      const angles: number[] = [];
      const lights: number[][] = dots.map(() => []);
      // Once all of them have begun.
      for (let at = 0; at < 2000; at += 10) {
        every.forEach((each) => (each.currentTime = 20_000 + at + 5));
        const { a, b } = new DOMMatrix(getComputedStyle(sweep).transform);
        angles.push((Math.atan2(b, a) * 180) / Math.PI);
        dots.forEach((dot, i) => lights[i].push(opacityOf(dot)));
      }
      return { duration: turn.effect!.getComputedTiming().duration, angles, lights };
    });
    expect(seen.duration).toBe(ms);
    const changes = (values: number[]) => values.slice(1).flatMap((value, i) => (Math.abs(value - values[i]) > 1e-4 ? [i + 1] : []));
    // Twenty in two seconds, each a tenth after the one before, and all as long.
    const steps = changes(seen.angles);
    expect(steps.length).toBeGreaterThanOrEqual(19);
    expect(steps.length).toBeLessThanOrEqual(20);
    expect(steps.slice(1).map((at, i) => (at - steps[i]) * 10)).toEqual(steps.slice(1).map(() => 100));
    const long = steps.map((at) => (seen.angles[at] - seen.angles[at - 1] + 360) % 360);
    for (const each of long) expect(each).toBeCloseTo((360 * 100) / ms, 1);
    for (const light of seen.lights) {
      expect(changes(light).length, "a dot fades, and not more often").toBeGreaterThan(0);
      expect(changes(light).length, "a dot fades, and not more often").toBeLessThanOrEqual(21);
    }
  });
}

test("with the pictures slowed the trail and the dots change at the same moments", async ({ page }) => {
  await installFakeBackend(page, { motion: "always", movingPictures: "balanced", pages: [[withWidget(keys("cpu", "CPU", 0, 0), CPU_91)]], looks: looksOfPlinth(RADAR) });
  await page.goto("/");
  await saying(page, CPU_91);
  const moments = await key(page).evaluate((element) => {
    const root = [...element.querySelectorAll("*")].find((each) => each.shadowRoot !== null)!.shadowRoot!;
    const every = root.getAnimations();
    every.forEach((each) => each.pause());
    const moving = [root.querySelector(".sweep")!, ...root.querySelectorAll(".tenth")];
    const found = new Set<number>();
    let before = "";
    for (let at = 0; at <= 1000; at += 10) {
      every.forEach((each) => (each.currentTime = 20_005 + at));
      const now = moving.map((each) => `${getComputedStyle(each).transform} ${getComputedStyle(each).opacity}`).join();
      if (at > 0 && now !== before) found.add(at);
      before = now;
    }
    return found.size;
  });
  // Any more, and each of them would be one more picture to paint.
  expect(moments).toBe(10);
});

for (const [movingPictures, least, most] of [["balanced", 19, 20], ["quality", 29, 30]] as const) {
  test(`the edge of an alarm beats as slowly as the rest moves: ${movingPictures}`, async ({ page }) => {
    await installFakeBackend(page, { motion: "always", movingPictures, pages: [[withWidget(keys("cpu", "CPU", 0, 0), CPU_91)]], looks: looksOfPlinth(RADAR) });
    await page.goto("/");
    await saying(page, CPU_91);
    const seen = await key(page).evaluate((element) => {
      const widget = element.querySelector(".plinth-widget")!;
      const [beat] = widget.getAnimations({ subtree: true });
      beat.pause();
      // All of a beat, which takes two seconds.
      return Array.from({ length: 200 }, (_, at) => {
        beat.currentTime = at * 10 + 5;
        return Number(getComputedStyle(widget, "::before").opacity);
      });
    });
    // One more picture to draw each time it changes, which is all of the panel.
    const changes = seen.slice(1).filter((opacity, at) => opacity !== seen[at]).length;
    expect(changes).toBeGreaterThanOrEqual(least);
    expect(changes).toBeLessThanOrEqual(most);
    // It goes as far all the same.
    expect(Math.min(...seen)).toBeLessThan(0.2);
    expect(Math.max(...seen)).toBeGreaterThan(0.7);
  });
}

test("the edge of an alarm is thinner in a small button, and leaves its middle seen", async ({ page }) => {
  await installFakeBackend(page, { pages: [[withWidget(keys("cpu", "CPU", 0, 0), CPU_91)]], looks: looksOfPlinth(RADAR) });
  await page.goto("/");
  await saying(page, CPU_91);
  /** How far it goes into the button, and the shortest side of it. */
  const edge = () =>
    key(page).evaluate((element) => {
      const [, blur, spread] = /0px 0px ([\d.]+)px ([\d.]+)px inset/.exec(getComputedStyle(element.querySelector(".plinth-widget")!, "::before").boxShadow)!;
      return { deep: Number(blur) + Number(spread), side: Math.min(element.clientWidth, element.clientHeight) };
    });
  expect((await edge()).deep, "in a large one").toBeCloseTo(24, 1);
  await page.setViewportSize({ width: 220, height: 80 });
  await expect.poll(async () => (await edge()).side).toBeLessThan(80);
  const { deep, side } = await edge();
  expect(deep).toBeGreaterThan(5);
  expect(deep / side).toBeLessThan(0.25);
});

test("a lock that is on goes red in the alarm of its widget", async ({ page }) => {
  const toggled: ThemeVars = { ...DANGER_STYLE, "--plinth-color-button-background-toggled": "#491d20", "--plinth-color-button-text-toggled": "#f7e3e5" };
  const lock = { ...withWidget(keys("cpu", "CPU", 0, 0), CPU_91), actionKind: "app", appAction: "toggle_lock", style: toggled } as const;
  await installFakeBackend(page, { pages: [[lock]], looks: looksOfPlinth(RADAR), locked: true });
  await page.goto("/");
  await saying(page, CPU_91);
  await expect(key(page)).toHaveAttribute("aria-pressed", "true");
  await expect(key(page)).toHaveCSS("background-color", "rgb(73, 29, 32)");
  await expect(key(page).locator(".plinth-button__value")).toHaveCSS("color", "rgb(247, 227, 229)");
});

test("the radar goes in fifteen steps each second when nothing says otherwise", async ({ page }) => {
  await installFakeBackend(page, { motion: "always", pages: [[withWidget(keys("cpu", "CPU", 0, 0), CPU_91)]], looks: looksOfPlinth(RADAR) });
  await page.goto("/");
  await saying(page, CPU_91);
  const angles = await key(page).evaluate((element) => {
    const root = [...element.querySelectorAll("*")].find((each) => each.shadowRoot !== null)!.shadowRoot!;
    const sweep = root.querySelector(".sweep")!;
    const [turn] = sweep.getAnimations();
    turn.pause();
    return Array.from({ length: 100 }, (_, i) => {
      turn.currentTime = i * 10 + 5;
      return getComputedStyle(sweep).transform;
    });
  });
  expect(new Set(angles).size).toBe(15);
});

const MEMORY_61 = radarSaying({ level: "ok", numbers: { fill: 61, points: 6, mark: 0, warn: 85, alarm: 95 }, value: { text: "61", unit: "percent" } });

for (const [language, read] of [["es", /^19,5\sGB$/], ["en", /^19\.5\sGB$/], ["fr", /^19,5\sGo$/]] as const) {
  test(`the memory in gigabytes is drawn as its percent, and only its number changes: ${language}`, async ({ page }) => {
    const looks = [MEMORY_61, meterAt(GAUGE, 61, [85, 95]), meterAt(BAR, 61, [85, 95])];
    const text = language === "en" ? "19.5" : "19,5";
    const two = looks.flatMap((shown, col) =>
      [shown, inGigabytes(shown, text)].map((widget, row) => ({ ...withWidget(keys(`k${row}${col}`, `RAM ${row}${col}`, row, col), widget), style: STYLE })),
    );
    await installFakeBackend(page, { pages: [two], looks: looksOfPlinth(RADAR, GAUGE, BAR), templateLanguage: language });
    await page.setViewportSize({ width: 1400, height: 480 });
    await page.goto("/");
    for (const [col, shown] of looks.entries()) {
      const [percent, gigabytes] = [`RAM 0${col}`, `RAM 1${col}`];
      for (const name of [percent, gigabytes]) await saying(page, shown, name);
      const number = (name: string) => key(page, name).locator(".plinth-button__value");
      await expect(number(percent)).toHaveText(/^61\s?%$/);
      await expect(number(gigabytes)).toHaveText(read);
      if (shown.look === RADAR) {
        const dots = await key(page, percent).evaluate(dotsIn);
        expect(dots?.filter(({ seen }) => seen === "yes")).toHaveLength(6);
        expect((await key(page, gigabytes).evaluate(dotsIn))?.map(({ seen, colour }) => [seen, colour])).toEqual(dots?.map(({ seen, colour }) => [seen, colour]));
      } else {
        const [one, other] = [await paintedOf(page, FILLS.ok, percent), await paintedOf(page, FILLS.ok, gigabytes)];
        expect(all(one, "F").length).toBeGreaterThan(50);
        expect(other.rows).toEqual(one.rows);
      }
    }
  });
}

/** The smallest key a template can ask for: `size.button.min` goes down to 44 pixels. */
const SMALLEST = { ...defaultTheme.vars, "--plinth-size-button-min": "44px" };

for (const look of [RADAR, GAUGE, BAR] as const) {
  const name = look.split("/")[1];
  const full: WidgetDto =
    look === RADAR ? { ...CPU_91, numbers: { ...CPU_91.numbers, fill: 100, points: 10 }, value: { text: "100", unit: "percent" } } : meterAt(look, 100);

  for (const [what, keySize, least, shown] of [
    ["the smallest there is", 64, 24, [["CPU", full], ["RAM", inGigabytes(full, "127,8")], ["Speicherauslastung", full]]],
    ["the smallest a theme may ask for", 44, 12, [["CPU", full], ["RAM", full]]],
  ] as const) {
    for (const mode of ["fixed", "fill"] as const) {
      test(`the ${name} fits with its number and its name in a key: ${what}, ${mode}`, async ({ page }) => {
        // As many rows and columns as leave each key as small as it may be.
        const [cols, rows] = [6, 4];
        const rest = Array.from({ length: cols * rows - shown.length }, (_, i) => keys(`k${i}`, `K${i}`, Math.floor((i + shown.length) / cols), (i + shown.length) % cols));
        const mine = shown.map(([label, widget], col) => withWidget(keys(`w${col}`, label, 0, col), widget));
        const side = (many: number) => many * keySize + (many - 1) * 8 + 16;
        await page.setViewportSize({ width: side(cols) + 128, height: side(rows) });
        await installFakeBackend(page, {
          pages: [[...mine, ...rest]],
          looks: looksOfPlinth(look),
          theme: keySize === 44 ? SMALLEST : undefined,
          grid: { cols, rows, keySize, mode },
        });
        await page.goto("/");
        for (const [label, widget] of shown) {
          await saying(page, widget, label);
          const { width, height } = (await key(page, label).boundingBox())!;
          expect([Math.round(width), Math.round(height)], "as small as that").toEqual([keySize, keySize]);
          expect(await key(page, label).evaluate(unfitIn, least), label).toEqual([]);
          expect(await key(page, label).evaluate(placeIn), label).toBe(look === BAR ? "under" : "over");
        }
      });
    }
  }
}

/** A key wider than half as much again as it is tall, one almost square, and the smallest there is. */
for (const [what, width, height] of [["wide", 900, 300], ["almost square", 480, 300], ["the smallest", 314, 168]] as const) {
  test(`the foot of the letters of the name of a widget is seen, whatever its drawing: ${what}`, async ({ page }) => {
    const looks: WidgetDto[] = [CPU_46, meterAt(GAUGE, 46), meterAt(BAR, 46)];
    const mine = looks.flatMap((shown, col) => [
      withWidget(keys(`one${col}`, `Gpy${col}`, 0, col), shown),
      withWidget(keys(`two${col}`, `Typing speed gauge${col}`, 1, col), shown),
    ]);
    await page.setViewportSize({ width, height });
    await installFakeBackend(page, { pages: [mine], looks: looksOfPlinth(RADAR, GAUGE, BAR) });
    await page.goto("/");
    for (const [col, shown] of looks.entries()) await saying(page, shown, `Gpy${col}`);
    const names = await footRoom(page.locator(".page-slide .plinth-button__label"));
    expect(names).toHaveLength(6);
    expect(names.filter(({ room }) => room < FOOT).map(({ text, room }) => `${text}, ${room.toFixed(3)}`)).toEqual([]);
  });
}
