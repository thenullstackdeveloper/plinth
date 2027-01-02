// @ts-expect-error The project has no types of Node, and only what is read from the disk here needs them.
import { readFileSync } from "node:fs";

import { expect, test, type Locator, type Page } from "@playwright/test";

import type { ComponentDto, Effects, PageDto, ThemeVars } from "../src/adapters/panelApi";
import desktopLevels from "../src/testing/fixtures/bundled/desktop-levels.json" with { type: "json" };
import bundledDesktop from "../src/testing/fixtures/bundled/desktop.json" with { type: "json" };
import bundledInLanguages from "../src/testing/fixtures/bundled/in-languages.json" with { type: "json" };
import { cutTextsIn, roomWithout, splitWordsIn, STEP, tightestOf } from "./cutTexts";
import {
  calls,
  emitPanelChanged,
  emitWidgets,
  type FakeOptions,
  installFakeBackend,
  type SavedSettings,
  TEN_LANGUAGES,
  viewKey,
} from "./fakeBackend";
import { FOOT, footRoom } from "./footRoom";
import { box } from "./gestures";
import { unfitIn } from "./meters";
import { momentsOf } from "./moments";
import { type Dot, dotsIn, RADAR } from "./radar";
import { windowsLetters } from "./windowsLetters";

/** What a button says, once as it starts and once more for each state with its own: its label and its second line. */
type Faces = string[][];

/** The built-in `desktop/`, as `tests/generated.rs` writes it: its pages by their view key, and what they say in each language. */
const DESKTOP = bundledInLanguages["desktop/"] as unknown as {
  pages: Record<string, PageDto>;
  sidebar: ComponentDto[];
  /** The theme it is drawn with, when it is not the default one. */
  theme?: ThemeVars;
  texts: Record<string, { sidebar: Record<string, Faces>; pages: Record<string, { folder: string | null; buttons: Record<string, Faces> }> }>;
};

const HOME = "root/home";

/** The folders of `desktop/`, by the key of their page. */
const FOLDERS = Object.keys(DESKTOP.pages).filter((key) => key !== HOME);

/** An SVG all of one colour, as Rust sends one. */
const flat = (colour: string) =>
  `data:image/svg+xml;base64,${btoa(
    `<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24"><rect width="24" height="24" fill="${colour}"/></svg>`,
  )}`;

/** The picture behind the panel, of a colour that nothing else has. */
const BACKGROUND = { uri: flat("#ff00ff"), rgb: [255, 0, 255] };

/** `buttons` with what `texts` gives each as it starts. */
const saying = (buttons: ComponentDto[], texts: Record<string, Faces>): ComponentDto[] =>
  buttons.map((button) => {
    const [label, sublabel] = texts[button.id][0];
    return { ...button, label: label ?? null, ...(sublabel !== undefined && { sublabel }) };
  });

/**
 * `desktop/` whole in the language `tag`, without the buttons `gone`: Rust takes out those of the
 * launchers that open nothing, and the rest are sent as they were.
 */
function desktop(tag = "en", gone: string[] = []): FakeOptions {
  const texts = DESKTOP.texts[tag];
  const pageOf = (key: string) =>
    saying(DESKTOP.pages[key].components, texts.pages[key].buttons).filter(({ id }) => !gone.includes(id));
  const sidebar = saying(DESKTOP.sidebar, texts.sidebar);
  const ids = [...Object.values(DESKTOP.pages).flatMap(({ components }) => components), ...sidebar].flatMap(
    ({ iconId, imageId }) => [iconId, imageId],
  );
  const images = Object.fromEntries(ids.filter((id) => id !== undefined).map((id) => [id, flat("#808080")]));
  return {
    pages: [pageOf(HOME)],
    pageIds: ["home"],
    sidebar,
    images: { ...images, behind: BACKGROUND.uri },
    panelBackgroundId: "behind",
    templateLanguage: tag,
    ...(DESKTOP.theme !== undefined && { theme: DESKTOP.theme }),
    effects: bundledDesktop.view.effects as Effects,
    opens: Object.fromEntries(FOLDERS.map((key) => key.split("/")[0]).map((id) => [`open_${id}`, id])),
    folders: FOLDERS.map((key) => {
      const [id, page] = key.split("/");
      const { rows, cols } = DESKTOP.pages[key];
      return {
        id,
        name: texts.pages[key].folder ?? undefined,
        afterPress: "stay",
        pages: [pageOf(key)],
        pageIds: [page],
        grids: [{ rows, cols }],
      };
    }),
  };
}

/** The window, and the whole of a low touch screen. */
const WINDOW = { width: 900, height: 300 };
const TOUCH = { width: 1920, height: 480 };

/** Plinth with `template` on a panel of `size`: the window, or the display of that size. */
async function open(
  page: Page,
  template: FakeOptions,
  size = WINDOW,
  layout: SavedSettings["layout"] = "fill",
  motion: FakeOptions["motion"] = "reduced",
): Promise<void> {
  const display = { id: "touch", name: "touch", x: 0, y: 0, ...size, scale: 1, primary: true };
  await page.setViewportSize(size);
  await installFakeBackend(page, {
    ...template,
    displays: [display],
    saved: { monitor: display.id, fullScreen: size !== WINDOW, layout, keySize: "large" },
    motion,
  });
  await page.goto("/");
  await expect(keysOf(page).first()).toBeVisible();
  const heard = async () =>
    (await calls(page)).filter(({ cmd }) => cmd === "plugin:event|listen").map(({ args }) => (args as { event: string }).event);
  await expect.poll(heard).toContain("panel-changed");
}

/** The keys of the page on screen, those that only show a reading too. */
const keysOf = (page: Page): Locator => page.locator(".page-slide .plinth-button");

/** Puts `template`, `desktop/` in the language `tag`, on the panel, on its page `key`. */
async function show(page: Page, template: FakeOptions, key: string, tag = "en"): Promise<void> {
  await emitPanelChanged(page, template);
  await expect.poll(() => viewKey(page)).toBe(HOME);
  if (key !== HOME) {
    const [name] = DESKTOP.texts[tag].pages[HOME].buttons[`open_${key.split("/")[0]}`][0];
    await page.locator(".page-slide").getByRole("button", { name, exact: true }).click();
    await expect.poll(() => viewKey(page)).toBe(key);
  }
  await expect(page.locator(".page-slide")).toHaveCount(1);
  const shown = key === HOME ? template.pages![0] : template.folders!.find(({ id }) => key.startsWith(`${id}/`))!.pages[0];
  await expect(keysOf(page)).toHaveCount(shown.length);
}

type Box = { x: number; y: number; width: number; height: number };

/** How much of `a` is over `b`, across and down; none when either is 0 or less. */
const over = (a: Box, b: Box) => ({
  across: Math.min(a.x + a.width, b.x + b.width) - Math.max(a.x, b.x),
  down: Math.min(a.y + a.height, b.y + b.height) - Math.max(a.y, b.y),
});

/** The box of each key on screen, by its name. */
async function boxes(page: Page): Promise<Record<string, Box>> {
  const all = await keysOf(page).evaluateAll((keys) =>
    keys.map((key) => {
      const { x, y, width, height } = key.getBoundingClientRect();
      const name = key.getAttribute("aria-label") ?? key.querySelector(".plinth-button__label, .plinth-visually-hidden")?.textContent;
      return [name ?? "", { x, y, width, height }] as const;
    }),
  );
  const byName = Object.fromEntries(all);
  expect(Object.keys(byName)).toHaveLength(all.length);
  return byName;
}

for (const layout of ["fill", "fixed"] as const) {
  for (const size of [WINDOW, TOUCH]) {
    test(`no key of the desktop is over another with ${layout} keys at ${size.width} × ${size.height}`, async ({ page }) => {
      const template = desktop();
      await open(page, template, size, layout);
      const wrong: string[] = [];
      for (const key of [HOME, ...FOLDERS]) {
        await show(page, template, key);
        await expect(page.locator(".page-surface")).toHaveAttribute("data-mode", layout);
        const area = await box(page.getByRole("region", { name: "Page" }));
        const keys = Object.entries(await boxes(page));
        keys.forEach(([name, at], index) => {
          const inside = over(at, area);
          if (inside.across < at.width - 0.5 || inside.down < at.height - 0.5) wrong.push(`${key}: ${name} is out of the page`);
          for (const [other, there] of keys.slice(index + 1)) {
            const { across, down } = over(at, there);
            if (across > 0.5 && down > 0.5) wrong.push(`${key}: ${name} is over ${other}`);
          }
        });
      }
      expect(wrong).toEqual([]);
    });
  }
}

/**
 * What is wrong with the texts of the keys on screen: one out of its key, or one that does not fit and
 * is not cut with an ellipsis; and `dotted`, those that are.
 */
function textsOf(page: Page): Promise<{ wrong: string[]; dotted: string[] }> {
  return keysOf(page).evaluateAll((keys) => {
    const wrong: string[] = [];
    const dotted: string[] = [];
    for (const key of keys) {
      const face = key.getBoundingClientRect();
      for (const line of key.querySelectorAll<HTMLElement>(".plinth-button__label, .plinth-button__sublabel")) {
        const text = line.textContent ?? "";
        const at = line.getBoundingClientRect();
        const isInside =
          at.left >= face.left - 0.5 && at.right <= face.right + 0.5 && at.top >= face.top - 0.5 && at.bottom <= face.bottom + 0.5;
        if (!isInside || at.width === 0) wrong.push(`${text} is out of its key`);
        // The letters by themselves: `scrollWidth` is rounded.
        const range = document.createRange();
        range.selectNodeContents(line);
        if (range.getBoundingClientRect().width <= at.width + 0.5) continue;
        const { overflowX, textOverflow, whiteSpace } = getComputedStyle(line);
        if (overflowX === "clip" && textOverflow === "ellipsis" && whiteSpace === "nowrap") dotted.push(text);
        else wrong.push(`${text} is cut without dots`);
      }
    }
    return { wrong, dotted };
  });
}

for (const size of [WINDOW, TOUCH]) {
  test(`with fixed keys the names of the desktop stay in their key at ${size.width} × ${size.height}, and end in dots if they do not fit`, async ({
    page,
  }) => {
    test.slow();
    await open(page, desktop(), size, "fixed");
    const wrong: string[] = [];
    const dotted: Record<string, string[]> = {};
    for (const { tag } of TEN_LANGUAGES) {
      const template = desktop(tag);
      dotted[tag] = [];
      for (const key of [HOME, ...FOLDERS]) {
        await show(page, template, key, tag);
        const texts = await textsOf(page);
        wrong.push(...texts.wrong.map((what) => `${tag} ${key}: ${what}`));
        dotted[tag].push(...texts.dotted);
      }
    }
    expect(wrong).toEqual([]);
    // A long one is cut, and a short one is not: both are looked at.
    if (size === WINDOW) expect(dotted.es).toContain("Admin. de tareas");
    expect(dotted.es).not.toContain("Copiar");
  });
}

for (const size of [WINDOW, TOUCH]) {
  test(`the foot of the letters of every name of the desktop is seen at ${size.width} × ${size.height}`, async ({ page }) => {
    await open(page, desktop(), size);
    const cut: string[] = [];
    let onPictures = 0;
    for (const key of [HOME, ...FOLDERS]) {
      await show(page, desktop(), key);
      const names = keysOf(page).locator(".plinth-button__label, .plinth-button__sublabel");
      for (const { text, room } of await footRoom(names)) if (room < FOOT) cut.push(`${key}: ${text}, ${room.toFixed(3)}`);
      onPictures += await page.locator(".page-slide .plinth-button--image:not(.plinth-button--icon) .plinth-button__label").count();
    }
    expect(onPictures, "or those at the end of their button are not looked at").toBeGreaterThan(0);
    expect(cut).toEqual([]);
  });
}

/** Whether every pixel of `clip` is of the picture behind the panel. */
async function isBackground(page: Page, clip: Box): Promise<boolean> {
  const png = (await page.screenshot({ clip })).toString("base64");
  return page.evaluate(
    async ([base64, [red, green, blue]]) => {
      const image = new Image();
      image.src = `data:image/png;base64,${base64}`;
      await image.decode();
      const canvas = document.createElement("canvas");
      canvas.width = image.width;
      canvas.height = image.height;
      const context = canvas.getContext("2d");
      if (!context) throw new Error("no 2d context");
      context.drawImage(image, 0, 0);
      const { data } = context.getImageData(0, 0, image.width, image.height);
      for (let i = 0; i < data.length; i += 4) {
        if (data[i] !== red || data[i + 1] !== green || data[i + 2] !== blue) return false;
      }
      return data.length > 0;
    },
    [png, BACKGROUND.rgb] as const,
  );
}

test("with no game the cell of Games holds no key and shows what is behind", async ({ page }) => {
  await open(page, desktop());
  await show(page, desktop(), HOME);
  const before = await boxes(page);
  const cell = before.Games;
  // All of the cell but its edge, where the shadow of the keys next to it may fall.
  const edge = 16;
  const inner = { x: cell.x + edge, y: cell.y + edge, width: cell.width - 2 * edge, height: cell.height - 2 * edge };
  expect(await isBackground(page, inner)).toBe(false);

  await show(page, desktop("en", ["open_games"]), HOME);
  const { Games: _gone, ...others } = before;
  // The others are where they were, and none reaches the cell.
  const after = await boxes(page);
  expect(after).toEqual(others);
  for (const [name, at] of Object.entries(after)) {
    const { across, down } = over(at, cell);
    expect(across > 0.5 && down > 0.5, name).toBe(false);
  }
  const hit = await page.evaluate(
    ([x, y]) => document.elementFromPoint(x, y)?.closest("button, .plinth-button") ?? null,
    [cell.x + cell.width / 2, cell.y + cell.height / 2],
  );
  expect(hit).toBeNull();
  expect(await isBackground(page, inner)).toBe(true);
});

test("without Slack the other applications do not move", async ({ page }) => {
  await open(page, desktop());
  await show(page, desktop(), "apps/main");
  const { Slack, ...others } = await boxes(page);
  expect(Slack).toBeDefined();
  await show(page, desktop("en", ["launch_slack"]), "apps/main");
  expect(await boxes(page)).toEqual(others);
});

for (const { tag, names } of [
  { tag: "en", names: ["Volume down", "Volume up"] },
  { tag: "es", names: ["Bajar volumen", "Subir volumen"] },
]) {
  test(`the keys of the volume show only their icon and are found by their name in ${tag}`, async ({ page }) => {
    await open(page, desktop(tag));
    for (const name of names) {
      const key = page.getByRole("button", { name, exact: true });
      await expect(key).toBeVisible();
      await expect(key.locator(".plinth-button__icon")).toBeVisible();
      await expect(key.locator(".plinth-button__label")).toHaveCount(0);
      // What names it takes no room on the screen.
      const said = await box(key.getByText(name, { exact: true }));
      expect(Math.max(said.width, said.height)).toBeLessThanOrEqual(1);
    }
  });
}

test("the name with the least room to spare is found, and is no longer whole once its key loses that room", async ({ page }) => {
  await open(page, desktop("ru"));
  await show(page, desktop("ru"), "apps/main", "ru");
  const slide = page.locator(".page-slide");
  const faults = async () => [...(await slide.evaluate(splitWordsIn)), ...(await slide.evaluate(cutTextsIn))].join();
  expect(await faults()).toBe("");

  const { text, room, spare } = (await tightestOf(slide))!;
  expect(spare).toBeGreaterThan(0);
  expect(await faults()).toBe("");

  // The key itself, narrower: what is measured above narrows only the texts.
  const key = keysOf(page).filter({ hasText: text });
  const narrow = (share: number) =>
    // It fills its cell but for its margin.
    key.evaluate((element, less) => void (element.style.marginRight = `${less}px`), room - roomWithout(room, share));
  await narrow(spare);
  expect(await faults()).toBe("");
  await narrow(spare + STEP);
  expect(await faults()).toContain(text);
});

/** The pixels from each side of a key that its edge is looked for in. */
const EDGE = 16;
/** The pixels a mark may be further in or out: a double key shows its picture at another scale. */
const NEAR = 5;
/** What makes a mark, of 255: a line this much lighter or darker than the face of the key. */
const MARK = 15;

type Edges = Record<"top" | "bottom" | "left" | "right", number[]>;

/** How light the key `name` is, from 0 to 255, at each pixel from each of its sides in, along the middle of the side. */
async function edgesOf(page: Page, name: string): Promise<Edges> {
  const key = page.locator(".page-slide").getByRole("button", { name, exact: true });
  const png = (await key.screenshot()).toString("base64");
  return page.evaluate(
    async ([base64, depth]) => {
      const image = new Image();
      image.src = `data:image/png;base64,${base64}`;
      await image.decode();
      const { width, height } = image;
      const canvas = Object.assign(document.createElement("canvas"), { width, height });
      const context = canvas.getContext("2d");
      if (!context) throw new Error("no 2d context");
      context.drawImage(image, 0, 0);
      const { data } = context.getImageData(0, 0, width, height);
      const light = (x: number, y: number) => {
        const at = 4 * (y * width + x);
        return 0.2126 * data[at] + 0.7152 * data[at + 1] + 0.0722 * data[at + 2];
      };
      const side = (length: number, at: (along: number, inwards: number) => number) =>
        Array.from({ length: depth }, (_, inwards) => {
          const [from, to] = [Math.round(length * 0.3), Math.round(length * 0.7)];
          let sum = 0;
          for (let along = from; along < to; along += 1) sum += at(along, inwards);
          return sum / (to - from);
        });
      return {
        top: side(width, (x, y) => light(x, y)),
        bottom: side(width, (x, y) => light(x, height - 1 - y)),
        left: side(height, (y, x) => light(x, y)),
        right: side(height, (y, x) => light(width - 1 - x, y)),
      };
    },
    [png, EDGE] as const,
  );
}

/** How much lighter each pixel of an edge is than the face it ends in; its first one is the border of the key. */
const relief = (edge: number[]): number[] => {
  const face = edge.slice(-3).reduce((sum, light) => sum + light, 0) / 3;
  return edge.slice(1).map((light) => light - face);
};

/** The marks of the edge `single`, its lightest line and its darkest one, that `double` has not, or not half as strong. */
function lost(single: number[], double: number[]): string[] {
  return (["light", "dark"] as const).flatMap((mark) => {
    const [has, other] = [single, double].map((edge) => relief(edge).map((by) => (mark === "light" ? by : -by)));
    const most = Math.max(...has);
    if (most < MARK) return [];
    const at = has.indexOf(most);
    const found = Math.max(...other.slice(Math.max(0, at - NEAR), at + NEAR + 1));
    return found >= most / 2 ? [] : [`${mark} line, ${found.toFixed(0)} and not ${most.toFixed(0)}`];
  });
}

for (const size of [WINDOW, TOUCH]) {
  test(`a double key has the edges of a single one at ${size.width} × ${size.height}`, async ({ page }) => {
    const template = desktop();
    template.images = { ...template.images, ...bundledDesktop.images };
    await open(page, template, size);
    // The plastic alone, and still the name of the key.
    await page.addStyleTag({ content: ".plinth-button > :is(.plinth-button__icon, .plinth-button__text) { opacity: 0 }" });
    const edges: Record<string, Edges> = {};
    for (const [key, names] of [
      ["apps/main", ["Calculator", "Browser"]],
      ["media/main", ["Previous", "Play/Pause"]],
    ] as const) {
      await show(page, template, key);
      await page.evaluate(() => Promise.all([...document.images].map((image) => image.decode())));
      for (const name of names) edges[name] = await edgesOf(page, name);
    }
    const wrong: string[] = [];
    for (const [double, single] of [
      ["Previous", "Calculator"],
      ["Play/Pause", "Browser"],
    ]) {
      for (const side of ["top", "bottom", "left", "right"] as const) {
        wrong.push(...lost(edges[single][side], edges[double][side]).map((what) => `${double}, ${side}: ${what}`));
      }
    }
    expect(wrong).toEqual([]);
  });
}

for (const size of [WINDOW, TOUCH]) {
  for (const motion of ["always", "reduced"] as const) {
    const what = motion === "always" ? "sink while they are touched" : "keep their size with less motion";
    test(`the keys and the controls of the desktop ${what} at ${size.width} × ${size.height}`, async ({ page }) => {
      const template = desktop();
      template.images = { ...template.images, ...bundledDesktop.images };
      await open(page, template, size, "fill", motion);
      // The lock is the last one: once it is on, the others take no tap.
      for (const [where, name] of [
        [".page-slide", "Volume up"],
        [".sidebar", "Mouse"],
        [".sidebar", "Lock"],
      ]) {
        const key = page.locator(where).getByRole("button", { name, exact: true });
        const picture = key.locator("img.plinth-button__image");
        const [rest, drawn] = [await box(key), await box(picture)];
        await page.mouse.move(rest.x + rest.width / 2, rest.y + rest.height / 2);
        await page.mouse.down();
        expect(await key.evaluate((element) => element.matches(":active")), name).toBe(true);
        // Any change of size has run by then: it lasts 80 ms.
        await page.waitForTimeout(250);
        const scale = motion === "always" ? 0.96 : 1;
        const [held, heldPicture] = [await box(key), await box(picture)];
        // Its picture shrinks with it, and both towards the middle.
        for (const [now, before] of [[held, rest], [heldPicture, drawn]]) {
          expect(now.width / before.width, name).toBeCloseTo(scale, 2);
          expect(now.height / before.height, name).toBeCloseTo(scale, 2);
          expect(now.x + now.width / 2, name).toBeCloseTo(before.x + before.width / 2, 0);
          expect(now.y + now.height / 2, name).toBeCloseTo(before.y + before.height / 2, 0);
        }
        await page.mouse.up();
        await expect.poll(async () => (await box(key)).width, name).toBeCloseTo(rest.width, 1);
      }
    });
  }
}

/** What the panel of a phone and of a tablet held upright measures: the phone draws it at 75 %. */
for (const size of [
  { width: 549, height: 1220 },
  { width: 600, height: 960 },
]) {
  for (const side of ["bottom", "top"] as const) {
    test(`on a device of ${size.width} × ${size.height} the controls of the desktop are a row at the ${side}`, async ({ page }) => {
      const template = desktop();
      await open(page, { ...template, sidebarSide: side }, size);
      const bar = page.locator(".sidebar");
      const buttons = bar.locator(":scope > button");
      await expect(buttons).toHaveCount(template.sidebar!.length);
      const [row, keys] = [await box(bar), await box(page.getByRole("region", { name: "Page" }))];
      expect(row.width).toBeCloseTo(size.width, 0);
      expect(row.y + row.height, "over the page or under it").toBeLessThanOrEqual(side === "top" ? keys.y + 0.5 : size.height + 0.5);
      let after = -1;
      for (const one of await buttons.all()) {
        const [at, picture] = [await box(one), await box(one.locator(".plinth-button__image"))];
        expect(over(at, row).down, "whole in the row").toBeGreaterThanOrEqual(at.height - 0.5);
        expect(Math.min(at.width, at.height)).toBeGreaterThanOrEqual(43.9);
        expect(at.x, "one after another").toBeGreaterThan(after);
        after = at.x + at.width - 0.5;
        // Each is a picture, whole and to its edges.
        expect(over(picture, at).across).toBeGreaterThan(at.width - 6);
        expect(over(picture, at).down).toBeGreaterThan(at.height - 6);
      }
      expect(after).toBeLessThanOrEqual(size.width);
      expect(await page.evaluate(() => document.documentElement.scrollHeight <= innerHeight)).toBe(true);
      // Quit asks there too.
      await bar.getByRole("button", { name: "Quit", exact: true }).click();
      await expect(page.getByRole("alertdialog", { name: "Quit Plinth?", exact: true })).toBeVisible();
    });
  }
}

// --- The two meters of `home`, the processor and the memory ---

type Level = "ok" | "warn" | "alarm";

/** The two keys in each level, as Rust sends them, and their pictures: `tests/night_shift.rs` of `plinth-tauri` writes them. */
const METERS = desktopLevels as unknown as { levels: Record<Level | "unread", [ComponentDto, ComponentDto]>; images: Record<string, string> };
const METER_IDS = ["cpu", "memory"];

/** The smallest panel the template fits: `the_desktop_asks_for_640_by_272`. */
const SMALLEST = { width: 640, height: 272 };
const SIZES = [TOUCH, WINDOW, SMALLEST];

const radarOfPlinth = (): string => readFileSync(new URL("../../plugins/performance-meter/looks/radar.svg", import.meta.url), "utf8");

/** `desktop/` in the language `tag` with its two meters in `level`, their drawing and every picture of `home` that stands still. */
function metered(level: Level, tag = "en"): FakeOptions {
  const template = desktop(tag);
  const home = template.pages![0].map((key) => METERS.levels[level].find(({ id }) => id === key.id) ?? key);
  return {
    ...template,
    pages: [home],
    images: { ...template.images, ...bundledDesktop.images, ...METERS.images },
    looks: { [RADAR]: radarOfPlinth() },
  };
}

/** One of the two meters: only the first does something. */
const meter = (page: Page, id: string): Locator => page.locator(".page-slide .plinth-button", { has: page.getByText(id === "cpu" ? "CPU" : "RAM", { exact: true }) });

/** Waits until both are drawn in `level`. */
async function isIn(page: Page, level: Level): Promise<void> {
  for (const id of METER_IDS) {
    const told = () =>
      meter(page, id).evaluate((key) => {
        const host = [...key.querySelectorAll<HTMLElement>("*")].find((each) => each.shadowRoot !== null);
        return host?.shadowRoot?.querySelector("svg") ? host.dataset.level : "no drawing";
      });
    await expect.poll(told, `${id} in ${level}`).toBe(level);
  }
}

const rgb = (hex: string) => [1, 3, 5].map((at) => parseInt(hex.slice(at, at + 2), 16));
/** As the sheet they were agreed on has them: how many dots, which of them is the mark, and the colours of the drawing and of the key. */
const DRAWN = {
  ok: { dots: { cpu: 4, memory: 8 }, marked: null, dot: "#7dffa0", key: ["#0a2415", "#d8ffe2", "#cdb88c"], glass: "green" },
  warn: { dots: { cpu: 7, memory: 8 }, marked: "#ff5a3c", dot: "#7dffa0", key: ["#0a2415", "#d8ffe2", "#cdb88c"], glass: "green" },
  alarm: { dots: { cpu: 9, memory: 9 }, marked: null, dot: "#ff7a5c", key: ["#5e1409", "#fff1dc", "#ff9a7a"], glass: "red" },
} as const;

/** The red, green and blue of `target` as it is painted, all of it together. */
async function meanOf(target: Locator): Promise<number[]> {
  const png = (await target.screenshot({ animations: "disabled" })).toString("base64");
  return target.page().evaluate(async (base64) => {
    const image = new Image();
    image.src = `data:image/png;base64,${base64}`;
    await image.decode();
    const canvas = Object.assign(document.createElement("canvas"), { width: image.width, height: image.height });
    const context = canvas.getContext("2d")!;
    context.drawImage(image, 0, 0);
    const { data } = context.getImageData(0, 0, image.width, image.height);
    return [0, 1, 2].map((channel) => data.reduce((sum, value, at) => (at % 4 === channel ? sum + value : sum), 0) / (data.length / 4));
  }, png);
}

for (const size of SIZES) {
  test(`its meters are green radars with their glass, and all red in the alarm, at ${size.width} × ${size.height}`, async ({ page }) => {
    await open(page, metered("ok"), size);
    for (const level of ["ok", "warn", "alarm", "ok"] as const) {
      const now = METERS.levels[level].map(({ id, widget, style, imageId }) => [id, { widget: widget!, style: style ?? {}, imageId }] as const);
      await emitWidgets(page, Object.fromEntries(now));
      await isIn(page, level);
      const { dots, marked, dot, key, glass } = DRAWN[level];
      for (const id of ["cpu", "memory"] as const) {
        const what = `${id}, ${level}`;
        const count = dots[id];
        const lit = async () => ((await meter(page, id).evaluate(dotsIn)) ?? []).filter(({ seen }: Dot) => seen === "yes").map(({ colour }) => colour);
        const expected = Array.from({ length: count }, (_, at) => rgb(marked !== null && at === count - 1 ? marked : dot));
        await expect.poll(lit, what).toEqual(expected);
        const colours = () =>
          meter(page, id).evaluate((button) => {
            const numbers = (colour: string) => [...colour.matchAll(/[\d.]+/g)].map(Number).slice(0, 3);
            const own = getComputedStyle(button);
            return [own.backgroundColor, getComputedStyle(button.querySelector(".plinth-button__label")!).color, own.borderTopColor].map(numbers);
          });
        await expect.poll(colours, what).toEqual(key.map(rgb));
        // Its picture is the one of its level, and it is what is seen behind.
        const picture = meter(page, id).locator("img.plinth-button__image");
        await expect(picture, what).toHaveAttribute("src", METERS.images[METERS.levels[level].find((one) => one.id === id)!.imageId!]);
        await picture.evaluate((image: HTMLImageElement) => image.decode());
        const [red, green] = await meanOf(meter(page, id));
        expect(glass === "green" ? green - red : red - green, `${what}: ${red.toFixed()} of red and ${green.toFixed()} of green`).toBeGreaterThan(15);
      }
    }
  });
}

test("a tap on the meter of the processor is a press, and the one of the memory takes none", async ({ page }) => {
  await open(page, metered("ok"));
  await isIn(page, "ok");
  const presses = async () => (await calls(page)).filter(({ cmd }) => cmd === "press").map(({ args }) => (args as { componentId: string }).componentId);
  // First the one that takes none: a press of it would come before the other.
  for (const id of ["memory", "cpu"]) {
    const { x, y, width, height } = await box(meter(page, id));
    await page.mouse.click(x + width / 2, y + height / 2);
  }
  await expect.poll(presses).toEqual(["cpu"]);
  await expect(page.getByRole("button", { name: /^CPU\b/ })).toBeVisible();
  await expect(page.getByRole("button", { name: /^RAM\b/ })).toHaveCount(0);
});

/** How long the shortest frame of an animated WebP is, in milliseconds: the three bytes after the box of each `ANMF`. */
function shortestFrame(path: string): number {
  const file: Uint8Array = readFileSync(new URL(`../../crates/plinth-tauri/bundled-templates/desktop/${path}`, import.meta.url));
  const view = new DataView(file.buffer, file.byteOffset, file.byteLength);
  const frames: number[] = [];
  for (let at = 12; at < file.length; ) {
    const [name, size] = [String.fromCharCode(...file.subarray(at, at + 4)), view.getUint32(at + 4, true)];
    if (name === "ANMF") frames.push(view.getUint32(at + 20, true) & 0xffffff);
    at += 8 + size + (size % 2);
  }
  return Math.min(...frames);
}

test("its meters ask for no more pictures each second than the background there was", async ({ page }) => {
  await open(page, metered("alarm"), TOUCH, "fill", "always");
  await isIn(page, "alarm");
  const { moments, animations } = await momentsOf(page);
  expect(animations).toBeGreaterThanOrEqual(24);
  const cabin = shortestFrame("images/cabin.webp");
  expect(cabin).toBeGreaterThan(50);
  expect(moments.length).toBeGreaterThan(0);
  expect(moments.length).toBeLessThanOrEqual(Math.ceil(1000 / cabin));
});

for (const size of SIZES) {
  test(`its meters take the room their readings took at ${size.width} × ${size.height}`, async ({ page }) => {
    // As it was: two texts, in the same place.
    const before = desktop();
    before.pages = [before.pages![0].map(({ widget: _, ...key }) => (METER_IDS.includes(key.id) ? { ...key, label: key.id === "cpu" ? "CPU 46%" : "RAM 82%" } : key))];
    await open(page, before, size);
    const all = () => keysOf(page).evaluateAll((keys) => keys.map((key) => key.getBoundingClientRect().toJSON() as Box));
    const were = await all();
    await emitPanelChanged(page, metered("alarm"));
    await isIn(page, "alarm");
    expect(await all()).toEqual(were);
  });
}

for (const size of SIZES) {
  for (const isWindows of [false, true]) {
    test(`home is whole with its meters in every language at ${size.width} × ${size.height}${isWindows ? ", with the letters of Windows" : ""}`, async ({ page }) => {
      test.slow();
      await open(page, metered("ok"), size);
      const { family, css } = windowsLetters();
      if (isWindows) {
        await page.addStyleTag({ content: `${css}\n.panel * { font-family: ${family} !important; }` });
      }
      const wrong: string[] = [];
      for (const { tag } of TEN_LANGUAGES) {
        for (const level of ["ok", "warn", "alarm"] as const) {
          const template = metered(level, tag);
          await emitPanelChanged(page, template);
          await expect(page.locator(".page-slide")).toHaveCount(1);
          await expect(keysOf(page)).toHaveCount(template.pages![0].length);
          await isIn(page, level);
          if (isWindows) {
            await page.evaluate(() => document.fonts.ready);
            const faces = () => page.evaluate((name) => [...document.fonts].filter((face) => face.family === name).map(({ status }) => status), family);
            await expect.poll(faces, "its text and its numbers are of those letters").toEqual(["loaded", "loaded"]);
          }
          const faults: string[] = [];
          for (const id of METER_IDS) faults.push(...(await meter(page, id).evaluate(unfitIn)).map((what) => `${id}: ${what}`));
          const slide = page.locator(".page-slide");
          faults.push(...(await slide.evaluate(cutTextsIn)).map((text) => `«${text}» is cut`));
          // In the smallest panel some names of the folders go on in another line, as they did: whole all the same.
          for (const one of size === SMALLEST ? METER_IDS.map((id) => meter(page, id)) : [slide]) {
            faults.push(...(await one.evaluate(splitWordsIn)).map((word) => `${word} is split`));
          }
          const area = await box(page.getByRole("region", { name: "Page" }));
          const keys = await keysOf(page).evaluateAll((all) => all.map((key) => key.getBoundingClientRect().toJSON() as Box));
          keys.forEach((at, index) => {
            const inside = over(at, area);
            if (inside.across < at.width - 0.5 || inside.down < at.height - 0.5) faults.push(`the key ${index} is out of the page`);
            for (const there of keys.slice(index + 1)) {
              const { across, down } = over(at, there);
              if (across > 0.5 && down > 0.5) faults.push(`the key ${index} is over another`);
            }
          });
          wrong.push(...faults.map((what) => `${tag}, ${level}: ${what}`));
        }
      }
      expect(wrong).toEqual([]);
    });
  }
}
