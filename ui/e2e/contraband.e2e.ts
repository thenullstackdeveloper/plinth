// @ts-expect-error The project has no types of Node, and only what is read from the disk here needs them.
import { existsSync, readFileSync } from "node:fs";

import { expect, test, type Locator, type Page } from "@playwright/test";

// @ts-expect-error The drawing is a script, with no types.
import { CLEAR, LOOPS, PICTURES } from "../scripts/contraband/drawing.mjs";
import type { ComponentDto, PageDto, ThemeVars } from "../src/adapters/panelApi";
import bundledInLanguages from "../src/testing/fixtures/bundled/in-languages.json" with { type: "json" };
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

const HOME = "root/home";
/** The pages of its folders, by their view key. */
const FOLDERS = ["apps/main", "browser/main", "games/main", "media/main", "windows/main"];

/** The window, and the whole of a low touch screen. */
const WINDOW = { width: 900, height: 300 };
const TOUCH = { width: 1920, height: 480 };

/** The built-in `contraband/`, as `tests/generated.rs` writes it. */
function written(): InLanguages {
  const template = (bundledInLanguages as unknown as Record<string, InLanguages | undefined>)["contraband/"];
  expect(template, "`in-languages.json` has no `contraband/`").toBeDefined();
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

/** The file `name` of its pictures, as the template has it. */
function pictureOf(name: string): string {
  const file = new URL(`../../crates/plinth-tauri/bundled-templates/contraband/images/${name}.webp`, import.meta.url);
  expect(existsSync(file), `${name}.webp is there`).toBe(true);
  return `data:image/webp;base64,${readFileSync(file).toString("base64")}`;
}

/** The pictures of its sidebar, by the name of their file. */
const CONTROLS = ["bar-back", "bar-lock-off", "bar-lock-on", "bar-mouse-off", "bar-mouse-on", "bar-quit"] as const;
type Control = (typeof CONTROLS)[number];
/** How large each is, in pixels. */
const DRAWN = { width: 264, height: 254 };
const controlPictures = () => Object.fromEntries(CONTROLS.map((name) => [name, pictureOf(name)])) as Record<Control, string>;

const TURNS = ["lock", "mouse"];

/** The most a square of a frame is from its drawing, as the mean of a channel: what the encoding changes, and a little more. */
const MOST_APART = 16;

/**
 * `contraband/` whole in the language `tag`, without the buttons `gone`, which are those of programs that are not
 * installed, over a picture of one colour that nothing else has. Its sidebar has the pictures `controls`.
 */
function contraband(tag = "en", { gone = [], controls = {} }: { gone?: string[]; controls?: Partial<Record<Control, string>> } = {}): FakeOptions {
  const template = written();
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
    opens: Object.fromEntries(FOLDERS.map((key) => key.split("/")[0]).map((id) => [`open_${id}`, id])),
    folders: FOLDERS.map((key) => {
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
for (const layout of ["fill", "fixed"] as const) {
  for (const size of [WINDOW, TOUCH]) {
    test(`no key of Contraband is over another, in any language, with ${layout} keys at ${size.width} × ${size.height}`, async ({ page }) => {
      test.slow();
      await open(page, contraband(), size, layout);
      await expect(page.locator(".page-surface")).toHaveAttribute("data-mode", layout);
      const wrong: string[] = [];
      for (const { tag } of TEN_LANGUAGES) {
        const template = contraband(tag);
        for (const key of [HOME, ...FOLDERS]) {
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

for (const size of [WINDOW, TOUCH]) {
  test(`the two bars of Contraband are whole at ${size.width} × ${size.height}`, async ({ page }) => {
    const bar: string = readFileSync(new URL("../../plugins/performance-meter/looks/bar.svg", import.meta.url), "utf8");
    const template = contraband();
    template.looks = { [BAR]: bar };
    // The longest number there is.
    template.pages = [template.pages![0].map((key) => (["cpu", "memory"].includes(key.id) ? { ...key, widget: meterAt(BAR, 100) } : key))];
    await open(page, template, size);
    for (const label of ["CPU", "RAM"]) {
      const meter = keysOf(page).filter({ has: page.getByText(label, { exact: true }) });
      await expect.poll(() => meter.evaluate(unfitIn), label).toEqual([]);
    }
  });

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

// --- Its pictures ---

test("the roof is seen at the corners of the pieces", async ({ page }) => {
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
  for (const name of CLEAR) seen[name] = await corners(pictureOf(name));
  expect(Object.keys(seen).length).toBeGreaterThan(0);
  expect(seen).toEqual(Object.fromEntries(Object.keys(seen).map((name) => [name, [0, 0, 0, 0]])));
  // And nowhere in the picture that is behind everything.
  expect(await corners(pictureOf("city"))).toEqual([255, 255, 255, 255]);
});

/** The pieces that move, with how many frames each has. The city is opaque, and is looked at with the files of the templates. */
const MOVING_PIECES = { planet: 120, case: 90, "case-tall": 90, stereo: 60, "stereo-tall": 60 };

/** A colour no drawing has: what is clear in a frame and not in its drawing, or the other way, is seen. */
const NO_DRAWING_HAS = "#ff00ff";
/**
 * What the planet is compared over, the colour of the city: to weigh little, all its frames are as clear as each other,
 * less than the drawing where it turns, with that colour mixed into theirs.
 */
const BEHIND: Record<string, string> = { planet: "#1d4550" };

for (const [name, count] of Object.entries(MOVING_PIECES)) {
  // One frame is painted over the others: what it does not repaint is still there.
  test(`each frame of the ${name} of Contraband is its drawing at that time, and nothing of the others is left`, async ({ page }) => {
    test.slow();
    await open(page, contraband(), WINDOW);
    const drawn = await drawnFrames(page, PICTURES[name], LOOPS?.[name], count);
    const { frames, worst } = await framesApart(page, pictureOf(name), drawn, BEHIND[name] ?? NO_DRAWING_HAS);
    expect(frames).toBe(count);
    test.info().annotations.push({ type: "apart", description: `${name} ${JSON.stringify(worst[0])}` });
    expect(worst.filter(({ apart }) => apart > MOST_APART)).toEqual([]);
  });
}

test("everything that moves in a picture of Contraband ends where its loop does", async ({ page }) => {
  const wrong: string[] = [];
  for (const [name, seconds] of Object.entries<number>(LOOPS ?? {})) {
    const loops = await loopsOf(page, PICTURES[name]);
    if (loops.length === 0) wrong.push(`${name}: nothing moves`);
    wrong.push(...loops.filter((each) => !Number.isInteger(Number(((seconds * 1000) / each).toFixed(6)))).map((each) => `${name}: ${each} ms in ${seconds} s`));
  }
  expect(Object.keys(LOOPS ?? {}).length, "no picture has a loop").toBeGreaterThan(0);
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

test("each picture of the controls of Contraband is the one its drawing gives", async ({ page }) => {
  const pictures = controlPictures();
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

/** Puts the sidebar with `pictures` on a panel that is open, with the lock and the mouse button on or off. It is in a folder, for Back to have where to go back to. */
async function showControls(page: Page, pictures: Record<Control, string>, isOn: boolean): Promise<void> {
  const template = contraband("en", { controls: pictures });
  // Behind is black: it is seen at the round corners of a key, and it is no part of a sign.
  await show(page, { ...template, images: { ...template.images, behind: flat("#000000") } }, "apps/main");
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

/** The sign of each control on a panel of `size`, by its picture. */
async function seenControls(page: Page, size: typeof WINDOW): Promise<Record<Control, SeenSign>> {
  const { signs } = await drawnControls(page, PICTURES, CONTROLS, DRAWN);
  await open(page, contraband(), size);
  const shots: Record<string, string>[] = [];
  for (const shown of [controlPictures(), signs]) {
    // The sign alone: nothing of the key it is on, whose border is light.
    if (shown === signs) await page.addStyleTag({ content: ".sidebar > .plinth-button { border-color: #000 !important; background: #000 !important; box-shadow: none !important; }" });
    const taken: Record<string, string> = {};
    for (const isOn of [false, true]) {
      await showControls(page, shown, isOn);
      const names = isOn ? { lock: "bar-lock-on", mouse: "bar-mouse-on" } : { back: "bar-back", lock: "bar-lock-off", mouse: "bar-mouse-off", quit: "bar-quit" };
      for (const [id, name] of Object.entries(names)) taken[name] = await shotOf(page, await box(control(page, id as keyof typeof CONTROL_ACTIONS)));
    }
    shots.push(taken);
  }
  const [painted, sign] = shots;
  const seen: Partial<Record<Control, SeenSign>> = {};
  for (const name of CONTROLS) seen[name] = await seenSign(page, painted[name], sign[name], signs[name]);
  return seen as Record<Control, SeenSign>;
}

for (const size of [WINDOW, TOUCH]) {
  test(`the sign of each control of Contraband is whole and stands out at ${size.width} × ${size.height}`, async ({ page }) => {
    const seen = Object.entries(await seenControls(page, size));
    test.info().annotations.push({ type: "contrast", description: seen.map(([name, { contrast }]) => `${name} ${contrast.toFixed(2)}`).join(", ") });
    const wrong = seen.flatMap(([name, { share, margin, contrast }]) => [
      ...(Math.abs(share - 1) > 0.05 ? [`${name}: ${(100 * share).toFixed(1)} % of its sign is seen`] : []),
      ...(margin < 4 ? [`${name}: its sign is ${margin} px from the edge`] : []),
      ...(contrast < 3 ? [`${name}: its sign has a contrast of ${contrast.toFixed(2)}`] : []),
    ]);
    expect(wrong).toEqual([]);
  });
}

test("the controls of Contraband are said by their name in every language", async ({ page }) => {
  await open(page, contraband(), WINDOW);
  for (const { tag } of TEN_LANGUAGES) {
    const { sidebar } = written().texts[tag];
    const names = ["back", "lock", "mouse", "quit"].map((id) => sidebar[id][0][0]);
    await emitPanelChanged(page, contraband(tag));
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
