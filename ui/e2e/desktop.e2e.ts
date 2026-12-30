import { expect, test, type Locator, type Page } from "@playwright/test";

import type { ComponentDto, PageDto, ThemeVars } from "../src/adapters/panelApi";
import bundledInLanguages from "../src/testing/fixtures/bundled/in-languages.json" with { type: "json" };
import {
  calls,
  emitPanelChanged,
  type FakeOptions,
  installFakeBackend,
  type SavedSettings,
  TEN_LANGUAGES,
  viewKey,
} from "./fakeBackend";
import { box } from "./gestures";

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
): Promise<void> {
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
        if (overflowX === "hidden" && textOverflow === "ellipsis" && whiteSpace === "nowrap") dotted.push(text);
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
