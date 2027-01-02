// @ts-expect-error The project has no types of Node, and only what is read from the disk here needs them.
import { existsSync, readFileSync } from "node:fs";

import { expect, test, type Locator, type Page } from "@playwright/test";

// @ts-expect-error The drawing is a script, with no types.
import { CLEAR, folderOf, LOOPS, PICTURES, STARTS } from "../scripts/contraband/drawing.mjs";
import type { ComponentDto, PageDto, ThemeVars } from "../src/adapters/panelApi";
import bundledInLanguages from "../src/testing/fixtures/bundled/in-languages.json" with { type: "json" };
import referenceInLanguages from "../src/testing/fixtures/reference/in-languages.json" with { type: "json" };
import { apart, drawnControls, seenSign, type SeenSign, shotOf } from "./controls";
import {
  asToggled,
  emitLocked,
  emitPanelChanged,
  type FakeOptions,
  installFakeBackend,
  type SavedSettings,
  TEN_LANGUAGES,
  viewKey,
} from "./fakeBackend";
import { box } from "./gestures";
import { areWindowsLetters, coloursOf, contrastsOf, hasItsPicture, inLevel, isIn, type Level, type Levels, meanOf, METER_IDS, meter, putIn, rgb, useWindowsLetters } from "./homeMeters";
import { BAR, meterAt, unfitIn } from "./meters";
import { changedIn, drawnFrames, framesApart, loopsOf } from "./moving";

/** What a button says, once as it starts and once more for each state with its own: its label and its second line. */
type Faces = string[][];

type InLanguages = {
  pages: Record<string, PageDto>;
  sidebar: ComponentDto[];
  theme?: ThemeVars;
  texts: Record<string, { sidebar: Record<string, Faces>; pages: Record<string, { folder: string | null; buttons: Record<string, Faces> }> }>;
};

/** What its script says of its pictures: the SVG of each, the seconds of the loop of those that move, the second each starts at and the ones with nothing behind. */
type Drawing = { PICTURES: Record<string, string>; LOOPS?: Record<string, number>; STARTS?: Record<string, number>; CLEAR: string[] };

/** One of the two templates of the workshop, with what is looked at in it. */
type Workshop = {
  name: string;
  /** Its key in the JSON of `tests/generated.rs`, and that JSON. */
  key: string;
  inLanguages: unknown;
  /** Its folder, from this one. */
  files: string;
  /** Its drawing. That of one is read by its tests, for only them to fail without it. */
  drawing: () => Promise<Drawing>;
  /** The pages of its folders, by their view key. */
  folders: string[];
  /** The picture behind the panel, which is opaque and moves, and how many frames it has. */
  behind: string;
  frames: number;
  /** The colour there is behind a piece that has it mixed into its own, for it to weigh little: what it is compared over. */
  over?: Record<string, string>;
  /** The pieces that move, with how many frames each has. */
  moving: Record<string, number>;
  /** Some of the pictures with nothing behind what they paint. */
  clear: string[];
};

const HOME = "root/home";

const CONTRABAND: Workshop = {
  name: "Contraband",
  key: "contraband/",
  inLanguages: bundledInLanguages,
  files: "../../crates/plinth-tauri/bundled-templates/contraband",
  drawing: async () => ({ PICTURES, LOOPS, STARTS, CLEAR }),
  folders: ["apps/main", "browser/main", "games/main", "media/main", "windows/main"],
  behind: "city",
  frames: 120,
  // All the frames of the planet are as clear as each other, which is not as its drawing is where it turns.
  over: { planet: "#1d4550" },
  moving: { planet: 120, case: 90, "case-tall": 90, stereo: 60, "stereo-tall": 60 },
  clear: ["planet", "case", "pad", "terminal", "stereo"],
};

const DIGITS = [1, 2, 3, 4, 5, 6, 7, 8, 9];

/** That for developers, which is not installed. */
const CONTRABAND_DEV: Workshop = {
  name: "Contraband Dev",
  key: "contraband-dev/",
  inLanguages: referenceInLanguages,
  files: "../../crates/plinth-tauri/tests/reference/contraband-dev",
  drawing: async () => {
    const script = "../scripts/contraband-dev/drawing.mjs";
    const own = (await import(script)) as Drawing;
    // What it has of Contraband may be drawn there.
    return { ...own, PICTURES: { ...PICTURES, ...own.PICTURES } };
  },
  folders: ["agents/main", "spaces/main", "tabs/main", "panes/main"],
  behind: "roof",
  frames: 120,
  moving: { agents: 120, tabs: 60, panes: 2 },
  clear: ["agents", "spaces", "tabs", "panes", ...DIGITS.map((digit) => `digit-${digit}`)],
};

const WORKSHOPS = [CONTRABAND, CONTRABAND_DEV];

/** The window, and the whole of a low touch screen. */
const WINDOW = { width: 900, height: 300 };
const TOUCH = { width: 1920, height: 480 };

/** The template `of`, as `tests/generated.rs` writes it. */
function written(of = CONTRABAND): InLanguages {
  const template = (of.inLanguages as Record<string, InLanguages | undefined>)[of.key];
  expect(template, `\`in-languages.json\` has no \`${of.key}\``).toBeDefined();
  return template!;
}

/** A picture all of one colour, as Rust sends one. */
const flat = (colour: string) =>
  `data:image/svg+xml;base64,${btoa(`<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24"><rect width="24" height="24" fill="${colour}"/></svg>`)}`;

/** `buttons` with what `texts` gives each as it starts. */
const saying = (buttons: ComponentDto[], texts: Record<string, Faces>): ComponentDto[] =>
  buttons.map((button) => {
    const [label, sublabel] = texts[button.id][0];
    return { ...button, label: label ?? null, ...(sublabel !== undefined && { sublabel }) };
  });

/** The file `name` of the pictures of `of`, as the template has it. */
function pictureOf(name: string, of = CONTRABAND): string {
  const file = new URL(`${of.files}/${folderOf(name)}/${name}.webp`, import.meta.url);
  expect(existsSync(file), `${name}.webp is there`).toBe(true);
  return `data:image/webp;base64,${readFileSync(file).toString("base64")}`;
}

/** The pictures of its sidebar, by the name of their file. */
const CONTROLS = ["bar-back", "bar-lock-off", "bar-lock-on", "bar-mouse-off", "bar-mouse-on", "bar-quit"] as const;
type Control = (typeof CONTROLS)[number];
/** How large each is, in pixels. */
const DRAWN = { width: 264, height: 254 };
const controlPictures = (of: Workshop) => Object.fromEntries(CONTROLS.map((name) => [name, pictureOf(name, of)])) as Record<Control, string>;

const TURNS = ["lock", "mouse"];

/** The most a square of a frame is from its drawing, as the mean of a channel: what the encoding changes, and a little more. */
const MOST_APART = 16;

/**
 * `contraband/`, or the template `of`, whole in the language `tag`, without the buttons `gone`, which are those of
 * programs that are not installed, over a picture of one colour that nothing else has. Its sidebar has the pictures
 * `controls`.
 */
function contraband(
  tag = "en",
  { gone = [], controls = {}, of = CONTRABAND }: { gone?: string[]; controls?: Partial<Record<Control, string>>; of?: Workshop } = {},
): FakeOptions {
  const template = written(of);
  const texts = template.texts[tag];
  const pageOf = (key: string) => saying(template.pages[key].components, texts.pages[key].buttons).filter(({ id }) => !gone.includes(id));
  // Rust draws the template with the mouse kept off: its colours are those of a button that is on.
  const atRest = (style: ThemeVars = {}) =>
    Object.fromEntries(Object.entries(style).map(([name, colour]) => [name.replace(/-toggled$/, "-rest"), colour])) as ThemeVars;
  const sidebar = saying(template.sidebar, texts.sidebar).map((button) => ({
    ...button,
    imageId: `bar-${button.id}${TURNS.includes(button.id) ? "-off" : ""}`,
    style: atRest(button.style),
  }));
  const on = sidebar.filter(({ id }) => TURNS.includes(id)).map(({ id, style }) => [id, { imageId: `bar-${id}-on`, style: asToggled(style) }]);
  const ids = Object.values(template.pages).flatMap(({ components }) => components.flatMap(({ iconId, imageId }) => [iconId, imageId]));
  return {
    pages: [pageOf(HOME)],
    pageIds: ["home"],
    sidebar,
    on: Object.fromEntries(on),
    images: {
      ...Object.fromEntries([...ids.filter((id) => id !== undefined), ...CONTROLS].map((id) => [id, flat("#808080")])),
      ...controls,
      behind: flat("#ff00ff"),
    },
    panelBackgroundId: "behind",
    templateLanguage: tag,
    ...(template.theme !== undefined && { theme: template.theme }),
    opens: Object.fromEntries(of.folders.map((key) => key.split("/")[0]).map((id) => [`open_${id}`, id])),
    folders: of.folders.map((key) => {
      const [id, page] = key.split("/");
      const { rows, cols } = template.pages[key];
      return { id, name: texts.pages[key].folder ?? undefined, afterPress: "stay", pages: [pageOf(key)], pageIds: [page], grids: [{ rows, cols }] };
    }),
  };
}

/** Plinth with `template` on a panel of `size`: the window, or the display of that size. */
async function open(page: Page, template: FakeOptions, size: typeof WINDOW, layout: SavedSettings["layout"] = "fill"): Promise<void> {
  const display = { id: "touch", name: "touch", x: 0, y: 0, ...size, scale: 1, primary: true };
  await page.setViewportSize(size);
  await installFakeBackend(page, {
    ...template,
    displays: [display],
    saved: { monitor: display.id, fullScreen: size !== WINDOW, layout, keySize: "large" },
    motion: "reduced",
  });
  await page.goto("/");
  await expect(keysOf(page).first()).toBeVisible();
}

/** The keys of the page on screen, those that only show a reading too. */
const keysOf = (page: Page): Locator => page.locator(".page-slide .plinth-button");

/** Puts `template` on the panel, on its page `key`. */
async function show(page: Page, template: FakeOptions, key: string): Promise<void> {
  await emitPanelChanged(page, template);
  await expect.poll(() => viewKey(page)).toBe(HOME);
  const folder = key.split("/")[0];
  if (key !== HOME) {
    const name = template.pages![0].find(({ id }) => id === `open_${folder}`)!.label!;
    await page.locator(".page-slide").getByRole("button", { name, exact: true }).click();
    await expect.poll(() => viewKey(page)).toBe(key);
  }
  await expect(page.locator(".page-slide")).toHaveCount(1);
  const shown = key === HOME ? template.pages![0] : template.folders!.find(({ id }) => id === folder)!.pages[0];
  await expect(keysOf(page)).toHaveCount(shown.length);
}

type Box = { x: number; y: number; width: number; height: number };

/** The name and the box of each key on screen. */
const boxes = (page: Page): Promise<(Box & { name: string })[]> =>
  keysOf(page).evaluateAll((keys) =>
    keys.map((key) => {
      const { x, y, width, height } = key.getBoundingClientRect();
      const name = key.getAttribute("aria-label") ?? key.querySelector(".plinth-button__label, .plinth-visually-hidden")?.textContent ?? "";
      return { name, x, y, width, height };
    }),
  );

/** How much of `a` is over `b`, across and down; none when either is 0 or less. */
const over = (a: Box, b: Box) => [
  Math.min(a.x + a.width, b.x + b.width) - Math.max(a.x, b.x),
  Math.min(a.y + a.height, b.y + b.height) - Math.max(a.y, b.y),
];

// That its texts are whole is looked at in `panel.e2e.ts`, as those of the others.
for (const { of, layout } of WORKSHOPS.flatMap((of) => (["fill", "fixed"] as const).map((layout) => ({ of, layout })))) {
  for (const size of [WINDOW, TOUCH]) {
    test(`no key of ${of.name} is over another, in any language, with ${layout} keys at ${size.width} × ${size.height}`, async ({ page }) => {
      test.slow();
      await open(page, contraband("en", { of }), size, layout);
      await expect(page.locator(".page-surface")).toHaveAttribute("data-mode", layout);
      const wrong: string[] = [];
      for (const { tag } of TEN_LANGUAGES) {
        const template = contraband(tag, { of });
        for (const key of [HOME, ...of.folders]) {
          await show(page, template, key);
          const area = await box(page.getByRole("region", { name: "Page" }));
          const keys = await boxes(page);
          keys.forEach((at, index) => {
            const [across, down] = over(at, area);
            if (across < at.width - 0.5 || down < at.height - 0.5) wrong.push(`${tag} ${key}: ${at.name} is out of the page`);
            for (const other of keys.slice(index + 1)) {
              if (over(at, other).every((side) => side > 0.5)) wrong.push(`${tag} ${key}: ${at.name} is over ${other.name}`);
            }
          });
        }
      }
      expect(wrong).toEqual([]);
    });
  }
}

// --- The two meters of `home`, the processor and the memory ---

/** The two keys of `contraband/` in each level. It is read here, and not imported, for only its tests to fail without it. */
function levelsOf(): Levels {
  const file = new URL("../src/testing/fixtures/bundled/contraband-levels.json", import.meta.url);
  expect(existsSync(file), "contraband-levels.json is there").toBe(true);
  return JSON.parse(readFileSync(file, "utf8")) as Levels;
}

/** `contraband/` in the language `tag` with its two meters in `level`, and their drawing. */
const metered = (meters: Levels, level: Level, tag = "en"): FakeOptions =>
  inLevel(contraband(tag), meters, level, { [BAR]: readFileSync(new URL("../../plugins/performance-meter/looks/bar.svg", import.meta.url), "utf8") });

/** In each level: what each says, what fills the bar, the key and its texts, and its screen, with the channels it has most and least of. */
const SCREENS = {
  ok: { says: { cpu: 46, memory: 46 }, fill: "#7fe3e0", key: ["#0a2027", "#eef6f2"], glass: "cyan", most: 2, least: 0 },
  warn: { says: { cpu: 74, memory: 88 }, fill: "#f3c94b", key: ["#2c2206", "#ffeebb"], glass: "amber", most: 0, least: 2 },
  alarm: { says: { cpu: 88, memory: 97 }, fill: "#ffb0bd", key: ["#541422", "#fff1ee"], glass: "red", most: 0, least: 1 },
} as const;
const GLASSES = Object.values(SCREENS).map(({ glass }) => glass);

/** How full the bar of a meter is, in percent, and with which colour. */
const filledIn = (key: Element) => {
  const host = [...key.querySelectorAll<HTMLElement>("*")].find((each) => each.shadowRoot !== null)!;
  const { fill } = getComputedStyle(host.shadowRoot!.querySelector(".full")!);
  return { fill: [...fill.matchAll(/[\d.]+/g)].map(Number), percent: Number(host.dataset.fill) };
};

for (const size of [WINDOW, TOUCH]) {
  test(`the bars of Contraband are on the screen of their level, and are read on it, at ${size.width} × ${size.height}`, async ({ page }) => {
    const meters = levelsOf();
    await open(page, metered(meters, "ok"), size);
    const contrasts: string[] = [];
    for (const level of ["ok", "warn", "alarm", "ok"] as const) {
      await putIn(page, meters, level);
      const { says, fill, key, glass, most, least } = SCREENS[level];
      for (const id of METER_IDS) {
        const what = `${id}, ${level}`;
        await expect(meter(page, id).locator(".plinth-button__value"), what).toHaveText(`${says[id]}%`);
        await expect.poll(() => meter(page, id).evaluate(filledIn), what).toEqual({ fill: rgb(fill), percent: says[id] });
        // The third is its edge, which it does not have.
        await expect.poll(async () => (await coloursOf(meter(page, id))).slice(0, 2), what).toEqual(key.map(rgb));
        await hasItsPicture(page, meters, level, id);
        const shown = await meter(page, id).locator("img.plinth-button__image").getAttribute("src");
        expect(shown === pictureOf(glass), `${what}: its screen is ${glass}.webp`).toBe(true);
        const mean = await meanOf(meter(page, id));
        expect(mean[most] - mean[least], `${what}: ${mean.map((one) => one.toFixed()).join(", ")} of red, green and blue`).toBeGreaterThan(10);
        for (const [text, contrast] of Object.entries(await contrastsOf(meter(page, id)))) {
          contrasts.push(`${what}: ${text} ${contrast.toFixed(2)}`);
          expect(contrast, `${what}: «${text}» on ${glass}.webp`).toBeGreaterThanOrEqual(4.5);
        }
      }
    }
    test.info().annotations.push({ type: "contrast", description: contrasts.join(", ") });
  });

  for (const isWindows of [false, true]) {
    test(`the two bars of Contraband are whole in every language at ${size.width} × ${size.height}${isWindows ? ", with the letters of Windows" : ""}`, async ({ page }) => {
      test.slow();
      const meters = levelsOf();
      // And with the longest number there is.
      const longest = structuredClone(meters);
      for (const { widget } of longest.levels.alarm) widget!.value!.text = "100";
      await open(page, metered(meters, "ok"), size);
      if (isWindows) await useWindowsLetters(page);
      const wrong: string[] = [];
      for (const { tag } of TEN_LANGUAGES) {
        for (const [of, level] of [[meters, "ok"], [meters, "warn"], [meters, "alarm"], [longest, "alarm"]] as const) {
          await emitPanelChanged(page, metered(of, level, tag));
          await expect(page.locator(".page-slide")).toHaveCount(1);
          await isIn(page, level);
          if (isWindows) await areWindowsLetters(page, true);
          for (const [at, id] of METER_IDS.entries()) {
            const { text } = of.levels[level][at].widget!.value!;
            await expect(meter(page, id).locator(".plinth-button__value")).toContainText(text);
            wrong.push(...(await meter(page, id).evaluate(unfitIn)).map((what) => `${tag}, ${level}, ${text}: ${id}: ${what}`));
          }
        }
      }
      expect(wrong).toEqual([]);
    });
  }
}

test("each screen of the meters of Contraband is the one its drawing gives, with nothing seen through it", async ({ page }) => {
  await open(page, contraband(), WINDOW);
  const drawn: string[] = [];
  for (const name of GLASSES) {
    expect(PICTURES[name], `${name} is drawn`).toBeDefined();
    // It is still: once is enough.
    drawn.push(...(await drawnFrames(page, PICTURES[name], 1, 1)));
  }
  for (const [at, name] of GLASSES.entries()) {
    const picture = pictureOf(name);
    const each = await Promise.all(drawn.map((other) => apart(page, picture, other)));
    expect(each[at], name).toBeLessThan(4);
    expect(Math.min(...each.filter((_, other) => other !== at)), `${name} is another one`).toBeGreaterThan(2 * each[at]);
    const clear = await page.evaluate(async (src) => {
      const image = new Image();
      image.src = src;
      await image.decode();
      const context = new OffscreenCanvas(image.width, image.height).getContext("2d")!;
      context.drawImage(image, 0, 0);
      return context.getImageData(0, 0, image.width, image.height).data.filter((value, channel) => channel % 4 === 3 && value < 255).length;
    }, picture);
    expect(clear, `pixels of ${name} something is seen through`).toBe(0);
  }
});

// Its bars and their screens are those of Contraband, byte by byte: what is its own is where they are.
for (const size of [WINDOW, TOUCH]) {
  test(`the two bars of ${CONTRABAND_DEV.name} are whole at ${size.width} × ${size.height}`, async ({ page }) => {
    const bar: string = readFileSync(new URL("../../plugins/performance-meter/looks/bar.svg", import.meta.url), "utf8");
    const template = contraband("en", { of: CONTRABAND_DEV });
    template.looks = { [BAR]: bar };
    // The longest number there is.
    template.pages = [template.pages![0].map((key) => (["cpu", "memory"].includes(key.id) ? { ...key, widget: meterAt(BAR, 100) } : key))];
    await open(page, template, size);
    for (const label of ["CPU", "RAM"]) {
      const meter = keysOf(page).filter({ has: page.getByText(label, { exact: true }) });
      await expect.poll(() => meter.evaluate(unfitIn), label).toEqual([]);
    }
  });
}

for (const size of [WINDOW, TOUCH]) {
  test(`without Steam its cell shows the roof and the other games do not move, at ${size.width} × ${size.height}`, async ({ page }) => {
    await open(page, contraband(), size);
    await show(page, contraband(), "games/main");
    const before = await boxes(page);
    const [steam, ...others] = ["Steam", "Battle.net", "Razer"].map((name) => before.find((key) => key.name === name)!);
    expect(before).toHaveLength(3);
    // The cell, but for its edge, where the shadow of the key next to it may fall; and as much of the last two columns, which have no key.
    const edge = 16;
    const cell = { x: steam.x + edge, y: steam.y + edge, width: steam.width - 2 * edge, height: steam.height - 2 * edge };
    const empty = { ...cell, x: cell.x + 4 * (others[0].x - steam.x) };
    const roof = await shotOf(page, empty);
    expect(await shotOf(page, cell), "it is seen with Steam too").not.toBe(roof);

    await show(page, contraband("en", { gone: ["launch_steam"] }), "games/main");
    expect(await boxes(page)).toEqual(others);
    expect(await shotOf(page, cell)).toBe(roof);
    const hit = ([x, y]: number[]) => document.elementFromPoint(x, y)?.closest("button, .plinth-button") ?? null;
    expect(await page.evaluate(hit, [cell.x + cell.width / 2, cell.y + cell.height / 2])).toBeNull();
  });
}

// --- What only the one for developers has ---

for (const size of [WINDOW, TOUCH]) {
  test(`each number of Contraband Dev is whole over the name of its key, in every language, at ${size.width} × ${size.height}`, async ({ page }) => {
    test.slow();
    await open(page, contraband("en", { of: CONTRABAND_DEV }), size);
    const wrong: string[] = [];
    for (const { tag } of TEN_LANGUAGES) {
      for (const key of ["spaces/main", "tabs/main"]) {
        await show(page, contraband(tag, { of: CONTRABAND_DEV }), key);
        const numbered = await keysOf(page).evaluateAll((keys) =>
          keys.flatMap((key) => {
            const label = key.querySelector(".plinth-button__label");
            const icon = key.querySelector(".plinth-button__icon")?.getBoundingClientRect();
            if (!/\d/.test(label?.textContent ?? "")) return [];
            const range = document.createRange();
            range.selectNodeContents(label!);
            const [letters, own] = [range.getBoundingClientRect(), key.getBoundingClientRect()];
            const isOver = icon !== undefined && icon.height > 0 && icon.top >= own.top && icon.left >= own.left && icon.right <= own.right && icon.bottom <= letters.top + 2;
            return [{ name: label!.textContent, isOver }];
          }),
        );
        if (numbered.length !== 9) wrong.push(`${tag} ${key}: ${numbered.length} keys have a number`);
        wrong.push(...numbered.filter(({ isOver }) => !isOver).map(({ name }) => `${tag} ${key}: «${name}» has no number over it`));
      }
    }
    expect(wrong).toEqual([]);
  });

  test(`the two programs of Contraband Dev are seen by their icon and said by their name, at ${size.width} × ${size.height}`, async ({ page }) => {
    await open(page, contraband("en", { of: CONTRABAND_DEV }), size);
    for (const name of ["1Password", "Slack"]) {
      const key = page.locator(".page-slide").getByRole("button", { name, exact: true });
      await expect(key).toHaveCount(1);
      const [icon, at] = [await box(key.locator(".plinth-button__icon")), await box(key)];
      expect(Math.min(...over(icon, at)), `the icon of ${name}`).toBeGreaterThanOrEqual(Math.min(icon.width, icon.height) - 0.5);
      const { width, height } = await box(key.getByText(name, { exact: true }));
      expect(Math.max(width, height), `${name} is written`).toBeLessThanOrEqual(1);
    }
  });
}

// --- Their pictures ---

for (const of of WORKSHOPS) test(`the roof is seen at the corners of the pieces of ${of.name}`, async ({ page }) => {
  const { CLEAR } = await of.drawing();
  /** How opaque each corner of a picture is, from 0 to 255. */
  const corners = (uri: string) =>
    page.evaluate(async (src) => {
      const image = new Image();
      image.src = src;
      await image.decode();
      const { width, height } = image;
      const context = new OffscreenCanvas(width, height).getContext("2d")!;
      context.drawImage(image, 0, 0);
      return [0, width - 1].flatMap((x) => [0, height - 1].map((y) => context.getImageData(x, y, 1, 1).data[3]));
    }, uri);
  const seen: Record<string, number[]> = {};
  for (const name of CLEAR) seen[name] = await corners(pictureOf(name, of));
  expect(Object.keys(seen)).toEqual(expect.arrayContaining(of.clear));
  expect(seen).toEqual(Object.fromEntries(Object.keys(seen).map((name) => [name, [0, 0, 0, 0]])));
  // And nowhere in the picture that is behind everything.
  expect(await corners(pictureOf(of.behind, of))).toEqual([255, 255, 255, 255]);
});

/** A colour no drawing has: what is clear in a frame and not in its drawing, or the other way, is seen. */
const NO_DRAWING_HAS = "#ff00ff";
for (const { of, name, count } of WORKSHOPS.flatMap((of) => Object.entries({ [of.behind]: of.frames, ...of.moving }).map(([name, count]) => ({ of, name, count })))) {
  // One frame is painted over the others: what it does not repaint is still there.
  test(`each frame of the ${name} of ${of.name} is its drawing at that time, and nothing of the others is left`, async ({ page }) => {
    test.slow();
    const { PICTURES, LOOPS, STARTS = {} } = await of.drawing();
    await open(page, contraband("en", { of }), WINDOW);
    // Of what is behind the panel one of every six is looked at: all its drawings are too much for a page.
    const drawn = await drawnFrames(page, PICTURES[name], LOOPS?.[name], name === of.behind ? count / 6 : count);
    const { frames, start, worst } = await framesApart(page, pictureOf(name, of), drawn, of.over?.[name] ?? NO_DRAWING_HAS);
    expect(frames).toBe(count);
    // What is seen with Reduce motion. What slows down to turn back is nearly the same for a few frames.
    const early = start / count - (STARTS[name] ?? 0) / LOOPS![name];
    expect(Math.abs(early - Math.round(early)), `of its loop, which it starts at ${start} of ${count}`).toBeLessThanOrEqual(0.05);
    test.info().annotations.push({ type: "apart", description: `${name} ${JSON.stringify(worst[0])}` });
    expect(worst.filter(({ apart }) => apart > MOST_APART)).toEqual([]);
  });
}

for (const of of WORKSHOPS) test(`everything that moves in a picture of ${of.name} ends where its loop does`, async ({ page }) => {
  const { PICTURES, LOOPS } = await of.drawing();
  const wrong: string[] = [];
  for (const [name, seconds] of Object.entries<number>(LOOPS ?? {})) {
    const loops = await loopsOf(page, PICTURES[name]);
    if (loops.length === 0) wrong.push(`${name}: nothing moves`);
    wrong.push(...loops.filter((each) => !Number.isInteger(Number(((seconds * 1000) / each).toFixed(6)))).map((each) => `${name}: ${each} ms in ${seconds} s`));
  }
  expect(Object.keys(LOOPS ?? {}).sort(), "the pictures with a loop").toEqual([of.behind, ...Object.keys(of.moving)].sort());
  expect(wrong).toEqual([]);
});

test("only the globe of the planet turns: its ring and its line are still", async ({ page }) => {
  await open(page, contraband(), WINDOW);
  const { width, height, outside } = await changedIn(page, await drawnFrames(page, PICTURES.planet, LOOPS?.planet, 24));
  expect(width, "nothing turns").toBeGreaterThan(0);
  // A ring is wider than what it goes round, and a line across it has its ends out of the disc.
  expect(width / height, `${width} × ${height} changes`).toBeLessThan(1.15);
  expect(outside, "pixels that change out of a disc").toBe(0);
});

for (const of of WORKSHOPS) test(`each picture of the controls of ${of.name} is the one its drawing gives`, async ({ page }) => {
  const { PICTURES } = await of.drawing();
  const pictures = controlPictures(of);
  const { whole } = await drawnControls(page, PICTURES, CONTROLS, DRAWN);
  for (const name of CONTROLS) {
    const each = await Promise.all(CONTROLS.map((other) => apart(page, pictures[name], whole[other])));
    const own = each[CONTROLS.indexOf(name)];
    // What the encoding changes a channel by, in the mean, and a little more.
    expect(own, name).toBeLessThan(4);
    expect(Math.min(...each.filter((one) => one !== own)), `${name} is another one`).toBeGreaterThan(2 * own);
  }
});

const CONTROL_ACTIONS = { back: "back", lock: "toggle_lock", mouse: "toggle_mouse_guard", quit: "quit" };
const control = (page: Page, id: keyof typeof CONTROL_ACTIONS): Locator => page.locator(`.sidebar > .plinth-button[data-app-action="${CONTROL_ACTIONS[id]}"]`);

/** Puts the sidebar of `of` with `pictures` on a panel that is open, with the lock and the mouse button on or off. It is in a folder, for Back to have where to go back to. */
async function showControls(page: Page, of: Workshop, pictures: Record<Control, string>, isOn: boolean): Promise<void> {
  const template = contraband("en", { of, controls: pictures });
  // Behind is black: it is seen at the round corners of a key, and it is no part of a sign.
  await show(page, { ...template, images: { ...template.images, behind: flat("#000000") } }, of.folders[0]);
  // Nothing is under the pointer, which would change the colour of a key.
  await page.mouse.move(0, 0);
  await expect(control(page, "back")).not.toHaveAttribute("aria-disabled");
  await page.evaluate(async (on) => {
    const { __TAURI_INTERNALS__: rust } = window as unknown as { __TAURI_INTERNALS__: { invoke: (cmd: string, args: unknown) => Promise<unknown> } };
    await rust.invoke("set_keep_mouse_off", { on });
  }, isOn);
  await emitLocked(page, isOn);
  for (const id of ["lock", "mouse"] as const) {
    await expect(control(page, id).locator("img.plinth-button__image")).toHaveAttribute("src", pictures[`bar-${id}-${isOn ? "on" : "off"}`]);
  }
  await page.evaluate(() => Promise.all([...document.images].map((image) => image.decode())));
  await page.evaluate(() => Promise.allSettled(document.getAnimations().map((one) => one.finished)));
}

/** Quit with the lock on, which dims it: it cannot be pressed. */
const LOCKED_QUIT = "bar-quit, dimmed";

/** The sign of each control of `of` on a panel of `size`, by its picture, and that of Quit once more with the lock on. */
async function seenControls(page: Page, of: Workshop, size: typeof WINDOW): Promise<Record<Control | typeof LOCKED_QUIT, SeenSign>> {
  const { PICTURES } = await of.drawing();
  const { signs } = await drawnControls(page, PICTURES, CONTROLS, DRAWN);
  await open(page, contraband("en", { of }), size);
  const shots: Record<string, string>[] = [];
  for (const shown of [controlPictures(of), signs]) {
    // The sign alone: nothing of the key it is on, whose border is light.
    if (shown === signs) await page.addStyleTag({ content: ".sidebar > .plinth-button { border-color: #000 !important; background: #000 !important; box-shadow: none !important; }" });
    const taken: Record<string, string> = {};
    for (const isOn of [false, true]) {
      await showControls(page, of, shown, isOn);
      if (isOn) await expect(control(page, "quit")).toHaveAttribute("aria-disabled", "true");
      const names = isOn ? { lock: "bar-lock-on", mouse: "bar-mouse-on", quit: LOCKED_QUIT } : { back: "bar-back", lock: "bar-lock-off", mouse: "bar-mouse-off", quit: "bar-quit" };
      for (const [id, name] of Object.entries(names)) taken[name] = await shotOf(page, await box(control(page, id as keyof typeof CONTROL_ACTIONS)));
    }
    shots.push(taken);
  }
  const [painted, sign] = shots;
  const seen: Record<string, SeenSign> = {};
  for (const name of CONTROLS) seen[name] = await seenSign(page, painted[name], sign[name], signs[name]);
  // Its sign is where it was: dimmed it is not white.
  seen[LOCKED_QUIT] = await seenSign(page, painted[LOCKED_QUIT], sign["bar-quit"], signs["bar-quit"]);
  return seen as Record<Control | typeof LOCKED_QUIT, SeenSign>;
}

for (const { of, size } of WORKSHOPS.flatMap((of) => [WINDOW, TOUCH].map((size) => ({ of, size })))) {
  test(`the sign of each control of ${of.name} is whole and stands out at ${size.width} × ${size.height}`, async ({ page }) => {
    const { [LOCKED_QUIT]: locked, ...controls } = await seenControls(page, of, size);
    const seen = Object.entries(controls);
    test.info().annotations.push({ type: "contrast", description: [...seen, [LOCKED_QUIT, locked] as const].map(([name, { contrast }]) => `${name} ${contrast.toFixed(2)}`).join(", ") });
    const wrong = seen.flatMap(([name, { share, margin, contrast }]) => [
      ...(Math.abs(share - 1) > 0.05 ? [`${name}: ${(100 * share).toFixed(1)} % of its sign is seen`] : []),
      ...(margin < 4 ? [`${name}: its sign is ${margin} px from the edge`] : []),
      ...(contrast < 3 ? [`${name}: its sign has a contrast of ${contrast.toFixed(2)}`] : []),
    ]);
    expect(wrong).toEqual([]);
    expect(locked.contrast, "Quit with the lock on is as Quit without it").toBeLessThan(controls["bar-quit"].contrast);
    // It cannot be pressed, and it is still seen what it is.
    expect(locked.contrast, "Quit with the lock on").toBeGreaterThanOrEqual(2);
  });
}

for (const of of WORKSHOPS) test(`the controls of ${of.name} are said by their name in every language`, async ({ page }) => {
  await open(page, contraband("en", { of }), WINDOW);
  for (const { tag } of TEN_LANGUAGES) {
    const { sidebar } = written(of).texts[tag];
    const names = ["back", "lock", "mouse", "quit"].map((id) => sidebar[id][0][0]);
    await emitPanelChanged(page, contraband(tag, { of }));
    const keys = page.locator(".sidebar").getByRole("button");
    await expect(keys).toHaveText(names);
    for (const [at, name] of names.entries()) {
      await expect(keys.nth(at)).toHaveAccessibleName(name);
      // It is not read: its picture says it.
      const { width, height } = await box(keys.nth(at).getByText(name, { exact: true }));
      expect(Math.max(width, height), `${tag}: ${name}`).toBeLessThanOrEqual(1);
    }
  }
});
