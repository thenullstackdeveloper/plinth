import { type BrowserContext, expect, type Locator, type Page, test } from "@playwright/test";

import svgStills from "../src/testing/fixtures/svg-stills.json" with { type: "json" };
import {
  app,
  calls,
  emitPanelChanged,
  emitReadings,
  type FakeOptions,
  game,
  hold,
  installFakeBackend,
  loopButton,
  readout,
  spanning,
} from "./fakeBackend";
import type { MovingPictures } from "../src/adapters/panelApi";
import { blankPoint, box, swipe } from "./gestures";

/**
 * A `size` × `size` image drawn by Chromium on the blank page the test starts
 * on, before the panel loads: what Rust would send as a `data:` URI. A WebP
 * at quality 1 is lossless.
 */
async function drawnImage(page: Page, size: number, type: "image/png" | "image/webp" | "image/jpeg"): Promise<string> {
  return page.evaluate(
    ([side, format]) => {
      const canvas = document.createElement("canvas");
      canvas.width = side;
      canvas.height = side;
      const context = canvas.getContext("2d");
      if (!context) throw new Error("no 2d context");
      context.fillStyle = "#c0392b";
      context.fillRect(0, 0, side, side);
      return canvas.toDataURL(format, 1);
    },
    [size, type] as const,
  );
}

const drawnPng = (page: Page, size: number) => drawnImage(page, size, "image/png");

/** `markup` as Rust sends an SVG: `data:image/svg+xml;base64,…`. */
const svgUri = (markup: string) => `data:image/svg+xml;base64,${btoa(markup)}`;

/** A red SVG square of 10 × 10. */
const SQUARE_SVG = svgUri(
  '<svg xmlns="http://www.w3.org/2000/svg" width="10" height="10"><rect width="10" height="10" fill="#c0392b"/></svg>',
);

/** How far the middle of each line of text of a key is from the middle of the key, by the text. */
const offCentre = (page: Page): Promise<Record<string, number>> =>
  page.locator(".page-slide .plinth-button").evaluateAll((keys) =>
    Object.fromEntries(
      keys.flatMap((key) => {
        const face = key.getBoundingClientRect();
        return [...key.querySelectorAll(".plinth-button__label, .plinth-button__sublabel")].map((line) => {
          const letters = document.createRange();
          letters.selectNodeContents(line);
          const { left, right } = letters.getBoundingClientRect();
          return [line.textContent ?? "", Math.abs((left + right) / 2 - (face.left + face.right) / 2)];
        });
      }),
    ),
  );

for (const layout of ["fill", "fixed"] as const) {
  test(`a key that only shows a reading has it in the middle, as a button has its name, with ${layout} keys`, async ({
    page,
  }) => {
    const over = { imageId: "t1i0" };
    await installFakeBackend(page, {
      pages: [
        [
          { ...game("button", "Map", 0, 0), ...over },
          { ...readout("clock", "9:05", 0, 1), ...over },
          { ...spanning(readout("memory", "RAM", 0, 2), 1, 2), ...over, sublabel: "41 %" },
          readout("plain", "12 %", 0, 4),
        ],
      ],
      images: { t1i0: SQUARE_SVG },
      saved: { monitor: null, fullScreen: false, layout, keySize: "large" },
    });
    await page.goto("/");
    await expect(page.locator(".page-surface")).toHaveAttribute("data-mode", layout);
    await expect(page.getByRole("img", { name: "9:05" })).toBeVisible();
    const off = await offCentre(page);
    expect(Object.keys(off)).toEqual(["Map", "9:05", "RAM", "41 %", "12 %"]);
    for (const [text, by] of Object.entries(off)) expect(by, text).toBeLessThanOrEqual(1);
  });
}

test("a button image fills the button and keeps its name", async ({ page }) => {
  const png = await drawnPng(page, 8);
  await installFakeBackend(page, {
    pages: [
      [
        { ...game("fireball", "Fireball", 0, 0), imageId: "t1i0" },
        game("volume_down", "Volume down", 0, 1),
        // An SVG is painted too, as an image like the others.
        { ...game("browser", "Browser", 0, 2), imageId: "t1i1" },
      ],
    ],
    images: { t1i0: png, t1i1: SQUARE_SVG },
  });
  await page.goto("/");

  const button = page.getByRole("button", { name: "Fireball" });
  await expect(button).toBeVisible();
  const image = button.locator("img");
  await expect.poll(() => image.evaluate((img: HTMLImageElement) => img.naturalWidth)).toBeGreaterThan(0);
  expect(await image.evaluate((img) => getComputedStyle(img).objectFit)).toBe("cover");

  // The face of the button: its box less `size.button.border-width` on every side.
  const border = await button.evaluate((el) => parseFloat(getComputedStyle(el).borderTopWidth));
  expect(border).toBeGreaterThan(0);
  const face = await box(button);
  const drawn = await box(image);
  expect(drawn.x).toBeCloseTo(face.x + border, 1);
  expect(drawn.y).toBeCloseTo(face.y + border, 1);
  expect(drawn.width).toBeCloseTo(face.width - 2 * border, 1);
  expect(drawn.height).toBeCloseTo(face.height - 2 * border, 1);

  // The button without an image has none; the one whose image is an SVG has its own.
  await expect(page.getByRole("button", { name: "Volume down" }).locator("img")).toHaveCount(0);
  const svg = page.getByRole("button", { name: "Browser" }).locator("img");
  await expect(svg).toHaveAttribute("src", SQUARE_SVG);
  await expect.poll(() => svg.evaluate((img: HTMLImageElement) => img.naturalWidth)).toBe(10);
});

test("the panel asks for the template images once at start and after a template change", async ({ page }) => {
  const [first, second] = [await drawnPng(page, 4), await drawnPng(page, 6)];
  await installFakeBackend(page, {
    pages: [[{ ...game("fireball", "Fireball", 0, 0), imageId: "t1i0" }]],
    images: { t1i0: first },
  });
  await page.goto("/");
  await expect(page.getByRole("button", { name: "Fireball" }).locator("img")).toHaveAttribute("src", first);

  const atStart = (await calls(page)).map((c) => c.cmd);
  expect(atStart.filter((cmd) => cmd === "template_images")).toHaveLength(1);
  expect(atStart.indexOf("template_images")).toBeLessThan(atStart.indexOf("render_state"));

  await emitPanelChanged(page, {
    pages: [[{ ...game("frostbolt", "Frostbolt", 0, 0), imageId: "t2i0" }]],
    images: { t2i0: second },
  });
  await expect(page.getByRole("button", { name: "Frostbolt" }).locator("img")).toHaveAttribute("src", second);

  // Exactly one more, and before the view it belongs to.
  const after = (await calls(page)).map((c) => c.cmd).slice(atStart.length);
  expect(after.filter((cmd) => cmd === "template_images")).toHaveLength(1);
  expect(after.filter((cmd) => cmd === "render_state")).toHaveLength(1);
  expect(after.indexOf("template_images")).toBeLessThan(after.indexOf("render_state"));
});

test("a webp button image renders", async ({ page }) => {
  const webp = await drawnImage(page, 6, "image/webp");
  // Chromium falls back to PNG for a format it cannot write.
  expect(webp).toMatch(/^data:image\/webp;base64,/);
  await installFakeBackend(page, {
    pages: [[{ ...game("fireball", "Fireball", 0, 0), imageId: "t1i0" }]],
    images: { t1i0: webp },
  });
  await page.goto("/");

  const image = page.getByRole("button", { name: "Fireball" }).locator("img");
  await expect(image).toHaveAttribute("src", webp);
  await expect.poll(() => image.evaluate((img: HTMLImageElement) => img.naturalWidth)).toBe(6);
});

/**
 * A GIF of 4 × 4 in two frames, red then blue, each shown half a second and
 * played forever, as Rust would send it.
 */
const ANIMATED_GIF =
  "data:image/gif;base64,R0lGODlhBAAEAIEAAMgoKChQyAAAAAAAACH/C05FVFNDQVBFMi4wAwEAAAAh+QQAMgAAACwAAAAABAAEAAACCgQIECBAgAABAgUAIfkEADIAAAAsAAAAAAQABAAAAgpMmDBhwoQJEyYFADs=";

test("an animated gif button image and a jpeg icon render", async ({ page }) => {
  const jpeg = await drawnImage(page, 6, "image/jpeg");
  expect(jpeg).toMatch(/^data:image\/jpeg;base64,/);
  await installFakeBackend(page, {
    pages: [
      [
        { ...game("fireball", "Fireball", 0, 0), imageId: "t1i0" },
        { ...game("frostbolt", "Frostbolt", 0, 1), iconId: "t1i1" },
      ],
    ],
    images: { t1i0: ANIMATED_GIF, t1i1: jpeg },
  });
  await page.goto("/");

  const gif = page.getByRole("button", { name: "Fireball" }).locator("img");
  await expect(gif).toHaveAttribute("src", ANIMATED_GIF);
  await expect.poll(() => gif.evaluate((img: HTMLImageElement) => img.naturalWidth)).toBe(4);
  const icon = page.getByRole("button", { name: "Frostbolt" }).locator("img");
  await expect(icon).toHaveAttribute("src", jpeg);
  await expect.poll(() => icon.evaluate((img: HTMLImageElement) => img.naturalWidth)).toBe(6);
});

test("with reduce motion an animated gif shows its first frame", async ({ page }) => {
  // Its first frame as Rust sends it: a PNG of the same size, by the GIF's id and `-still`.
  const still = await drawnPng(page, 4);
  await installFakeBackend(page, {
    pages: [[{ ...game("fireball", "Fireball", 0, 0), imageId: "t1i0" }]],
    images: { t1i0: ANIMATED_GIF, "t1i0-still": still },
    motion: "reduced",
  });
  await page.goto("/");

  const image = page.getByRole("button", { name: "Fireball" }).locator("img");
  await expect(image).toHaveAttribute("src", still);
  await expect.poll(() => image.evaluate((img: HTMLImageElement) => img.naturalWidth)).toBe(4);
});

test("an svg with a script reaches the page only as an image", async ({ page }) => {
  const scripted = svgUri(
    [
      '<svg xmlns="http://www.w3.org/2000/svg" width="12" height="8">',
      '<rect id="from-svg" width="12" height="8" fill="#2980b9"/>',
      "<script>document.title = 'svg ran';</script>",
      "</svg>",
    ].join(""),
  );
  expect(scripted).toMatch(/^data:image\/svg\+xml;base64,/);
  await installFakeBackend(page, {
    pages: [[{ ...game("fireball", "Fireball", 0, 0), imageId: "t1i0" }]],
    backgrounds: ["t1i0"],
    images: { t1i0: scripted },
  });
  await page.goto("/");

  const image = page.getByRole("button", { name: "Fireball" }).locator("img");
  await expect(image).toHaveAttribute("src", scripted);
  await expect.poll(() => image.evaluate((img: HTMLImageElement) => img.naturalWidth)).toBe(12);
  // As a page background, it is a CSS image too.
  expect(await page.locator(".page-slide").evaluate((el) => getComputedStyle(el).backgroundImage)).toBe(
    `url("${scripted}")`,
  );
  // None of its nodes enters the page.
  await expect(page.locator("#from-svg")).toHaveCount(0);
  await expect(page.locator("svg")).toHaveCount(0);
});

test("icon_with_label_icon_alone_and_hidden_label", async ({ page }) => {
  const icon = await drawnPng(page, 8);
  await installFakeBackend(page, {
    pages: [
      [
        { ...game("fireball", "Fireball", 0, 0), iconId: "t1i0" },
        { ...game("frostbolt", "Frostbolt", 0, 1), iconId: "t1i0", hideLabel: true },
        { ...game("browser", "Browser", 0, 2), hideLabel: true },
      ],
    ],
    sidebar: [
      { ...app("lock", "Lock", "toggle_lock", 0), iconId: "t1i0", hideLabel: true },
      app("switch_side", "Switch side", "switch_sidebar", 1),
      app("quit", "Quit", "quit", 2),
    ],
    images: { t1i0: icon },
    // On fixed keys: the icon at 45 % of the key's side.
    grid: { cols: 8, rows: 3, keySize: 80, mode: "fixed" },
  });
  await page.goto("/");
  const centre = (b: { x: number; y: number; width: number; height: number }) => ({
    x: b.x + b.width / 2,
    y: b.y + b.height / 2,
  });
  const clip = (el: Locator) => el.evaluate((node) => getComputedStyle(node).clip);

  // An icon with its label on a page key: the icon above the label, both
  // centred and inside the button.
  const fireball = page.getByRole("button", { name: "Fireball" });
  const withLabel = fireball.locator("img");
  await expect.poll(() => withLabel.evaluate((img: HTMLImageElement) => img.naturalWidth)).toBe(8);
  expect(await withLabel.getAttribute("alt")).toBe("");
  const label = fireball.getByText("Fireball");
  await expect(label).toBeVisible();
  expect(await clip(label)).toBe("auto");
  const [face, iconBox, text] = [await box(fireball), await box(withLabel), await box(label)];
  expect(iconBox.width).toBeGreaterThan(0);
  expect(iconBox.y + iconBox.height).toBeLessThanOrEqual(text.y);
  expect(centre(iconBox).x).toBeCloseTo(centre(face).x, 0);
  expect(centre(text).x).toBeCloseTo(centre(face).x, 0);
  expect(iconBox.y).toBeGreaterThanOrEqual(face.y);
  expect(text.y + text.height).toBeLessThanOrEqual(face.y + face.height);
  expect(text.x).toBeGreaterThanOrEqual(face.x);
  expect(text.x + text.width).toBeLessThanOrEqual(face.x + face.width);

  // An icon alone: in the middle of the button, which keeps its name.
  const frostbolt = page.getByRole("button", { name: "Frostbolt" });
  await expect(frostbolt).toBeVisible();
  const alone = frostbolt.locator("img");
  await expect.poll(() => alone.evaluate((img: HTMLImageElement) => img.naturalWidth)).toBe(8);
  const [frostFace, aloneBox] = [await box(frostbolt), await box(alone)];
  expect(centre(aloneBox).x).toBeCloseTo(centre(frostFace).x, 0);
  expect(centre(aloneBox).y).toBeCloseTo(centre(frostFace).y, 0);
  expect(await clip(frostbolt.getByText("Frostbolt"))).toBe("rect(0px, 0px, 0px, 0px)");

  // A hidden label without an icon: nothing is seen, and the name stays.
  const browser = page.getByRole("button", { name: "Browser" });
  await expect(browser).toBeVisible();
  await expect(browser.locator("img")).toHaveCount(0);
  expect(await clip(browser.getByText("Browser"))).toBe("rect(0px, 0px, 0px, 0px)");

  // The lock in the sidebar, as an icon alone: locked, it keeps its hidden name and shows pressed.
  const lock = page.getByRole("button", { name: "Lock" });
  await expect(lock.locator("img")).toHaveCount(1);
  expect(await clip(lock.getByText("Lock"))).toBe("rect(0px, 0px, 0px, 0px)");
  await lock.click();
  await expect(page.getByRole("button", { name: "Lock", exact: true })).toHaveAttribute("aria-pressed", "true");
});

test("icon and label grow with the button", async ({ page }) => {
  const icon = await drawnPng(page, 8);
  await installFakeBackend(page, {
    pages: [
      [
        { ...game("fireball", "Fireball", 0, 0), iconId: "t1i0" },
        { ...game("frostbolt", "Frostbolt", 0, 1), iconId: "t1i0" },
      ],
    ],
    images: { t1i0: icon },
  });
  const fireball = page.getByRole("button", { name: "Fireball" });
  const image = fireball.locator("img");
  const label = fireball.getByText("Fireball");
  /** The icon's side and the label's font size, with the window at `width` × `height`. */
  const measured = async (width: number, height: number) => {
    await page.setViewportSize({ width, height });
    await page.goto("/");
    await expect.poll(() => image.evaluate((img: HTMLImageElement) => img.naturalWidth)).toBe(8);
    return {
      icon: (await box(image)).width,
      font: await label.evaluate((el) => parseFloat(getComputedStyle(el).fontSize)),
    };
  };

  const small = await measured(900, 300);
  const large = await measured(1800, 600);
  expect(large.icon).toBeGreaterThan(small.icon);
  expect(large.font).toBeGreaterThan(small.font);
  // Both larger than on a fixed `Medium` key: 36px and `font.label.size` 16px.
  expect(small.icon).toBeGreaterThan(36);
  expect(small.font).toBeGreaterThan(16);
});

test("each page shows its effective background", async ({ page }) => {
  const [root, own] = [await drawnPng(page, 4), await drawnPng(page, 6)];
  await installFakeBackend(page, {
    pages: [[game("volume_up", "Volume up", 0, 0)], [game("browser", "Browser", 0, 0)], [game("games", "Games", 0, 0)]],
    // As Rust resolves them: page 1 takes the template's default, page 2 its
    // own, and page 3, with neither, none.
    backgrounds: ["t1i0", "t1i1"],
    images: { t1i0: root, t1i1: own },
  });
  await page.goto("/");
  const slide = page.locator(".page-slide");
  const background = () => slide.evaluate((el) => getComputedStyle(el).backgroundImage);

  await expect(page.getByRole("button", { name: "Volume up" })).toBeVisible();
  expect(await background()).toBe(`url("${root}")`);
  expect(await slide.evaluate((el) => getComputedStyle(el).backgroundSize)).toBe("cover");
  // It covers the page, not the sidebar, which keeps its opaque colour.
  const [area, cover] = [await box(page.getByRole("region", { name: "Page" })), await box(slide)];
  expect(cover).toEqual(area);
  const sidebar = await page.locator(".sidebar").evaluate((el) => {
    const style = getComputedStyle(el);
    return { image: style.backgroundImage, colour: style.backgroundColor };
  });
  expect(sidebar.image).toBe("none");
  expect(sidebar.colour).toMatch(/^rgb\(/);

  await swipe(page, await blankPoint(page), -400);
  await expect(page.getByRole("button", { name: "Browser" })).toBeVisible();
  // Once the leaving page is gone, the one on screen shows its own.
  await expect(slide).toHaveCount(1);
  expect(await background()).toBe(`url("${own}")`);

  await swipe(page, await blankPoint(page), -400);
  await expect(page.getByRole("button", { name: "Games" })).toBeVisible();
  await expect(slide).toHaveCount(1);
  expect(await background()).toBe("none");
});

// --- Animated SVGs with reduced motion ---

/** An animated SVG of the fixture Rust generates, with the still one it makes of it. */
type AnimatedSvg = keyof typeof svgStills;

/** The original of `name` and its still, as Rust sends them. */
const urisOf = (name: AnimatedSvg) => ({ moving: svgUri(svgStills[name].svg), still: svgUri(svgStills[name].still) });

/** What `template_images` answers for `name` as image `id`. */
const svgImages = (name: AnimatedSvg, id = "t1i0") => ({
  [id]: urisOf(name).moving,
  [`${id}-still`]: urisOf(name).still,
});

/** The source an `<img>` or a CSS background paints. */
const paintedBy = (el: Locator) =>
  el.evaluate((node) =>
    node instanceof HTMLImageElement
      ? node.getAttribute("src")
      : getComputedStyle(node).backgroundImage.replace(/^url\("(.*)"\)$/, "$1"),
  );

/** Each place an image goes: a template with image `id` there, what paints it and what to capture. */
const PLACES: {
  place: string;
  template: (id: string) => FakeOptions;
  painter: (page: Page) => Locator;
  shown: (page: Page) => Locator;
}[] = [
  {
    place: "panel background",
    template: (id) => ({ pages: [[game("browser", "Browser", 0, 0)]], panelBackgroundId: id }),
    painter: (page) => page.locator(".panel"),
    shown: (page) => page.locator(".panel"),
  },
  {
    place: "page background",
    template: (id) => ({ pages: [[game("browser", "Browser", 0, 0)]], backgrounds: [id] }),
    painter: (page) => page.locator(".page-slide"),
    shown: (page) => page.locator(".page-slide"),
  },
  {
    place: "key image",
    template: (id) => ({ pages: [[{ ...game("browser", "Browser", 0, 0), imageId: id }]] }),
    painter: (page) => page.getByRole("button", { name: "Browser" }).locator("img"),
    shown: (page) => page.getByRole("button", { name: "Browser" }),
  },
  {
    place: "icon",
    template: (id) => ({ pages: [[{ ...game("browser", "Browser", 0, 0), iconId: id }]] }),
    painter: (page) => page.getByRole("button", { name: "Browser" }).locator("img"),
    shown: (page) => page.getByRole("button", { name: "Browser" }),
  },
];

/** Waits until the page on screen has come in, so only an image can still move. */
async function settled(page: Page): Promise<void> {
  await expect(page.locator(".page-slide")).toHaveCSS("opacity", "1");
  await page.waitForTimeout(300);
}

/** Whether two captures of `el`, 700 ms apart, are the same. */
async function standsStill(page: Page, el: Locator): Promise<boolean> {
  await settled(page);
  const first = await el.screenshot();
  await page.waitForTimeout(700);
  return first.equals(await el.screenshot());
}

/** How far apart two captures, as PNGs in base64, are: the largest difference in one channel of one pixel, of 255. */
async function furthest(page: Page, one: string, other: string): Promise<number> {
  return page.evaluate(
    async (captures) => {
      const [a, b] = await Promise.all(
        captures.map(async (png) => {
          const image = new Image();
          image.src = `data:image/png;base64,${png}`;
          await image.decode();
          const canvas = document.createElement("canvas");
          canvas.width = image.width;
          canvas.height = image.height;
          const context = canvas.getContext("2d");
          if (!context) throw new Error("no 2d context");
          context.drawImage(image, 0, 0);
          return context.getImageData(0, 0, image.width, image.height);
        }),
      );
      if (a.width !== b.width || a.height !== b.height) return Number.POSITIVE_INFINITY;
      return a.data.reduce((most, value, i) => Math.max(most, Math.abs(value - b.data[i])), 0);
    },
    [one, other],
  );
}

for (const name of ["smil", "css", "negative-begin"] as const) {
  for (const { place, template, painter, shown } of PLACES) {
    test(`with reduce motion an animated svg stands still: ${name}, ${place}`, async ({ page }) => {
      await installFakeBackend(page, { ...template("t1i0"), images: svgImages(name), motion: "reduced" });
      await page.goto("/");

      await expect.poll(() => paintedBy(painter(page))).toBe(urisOf(name).still);
      expect(await standsStill(page, shown(page)), "two captures 700 ms apart are equal").toBe(true);
    });
  }
}

test("an svg that starts unseen stays unseen with reduce motion", async ({ page }) => {
  await installFakeBackend(page, {
    pages: [[game("browser", "Browser", 0, 0)]],
    panelBackgroundId: "t1i0",
    images: svgImages("fade-in"),
    motion: "reduced",
  });
  await page.goto("/");
  const panel = page.locator(".panel");
  await expect.poll(() => paintedBy(panel)).toBe(urisOf("fade-in").still);
  expect(await standsStill(page, panel), "two captures 700 ms apart are equal").toBe(true);

  // The same panel without its picture: nothing of it was seen.
  const captured = (await panel.screenshot()).toString("base64");
  await panel.evaluate((el) => {
    (el as HTMLElement).style.backgroundImage = "none";
  });
  expect(await furthest(page, captured, (await panel.screenshot()).toString("base64"))).toBe(0);
});

/** A key three times as wide as the others with image `images.t1i0`, captured on `on` with reduced motion. */
async function wideKey(on: Page, images: Record<string, string>): Promise<string> {
  await installFakeBackend(on, {
    pages: [[{ ...spanning(game("browser", "Browser", 0, 0), 1, 3), imageId: "t1i0" }, game("map", "Map", 1, 0)]],
    images,
    motion: "reduced",
  });
  await on.goto("/");
  const key = on.getByRole("button", { name: "Browser" });
  await expect.poll(() => key.locator("img").evaluate((img: HTMLImageElement) => img.complete)).toBe(true);
  // Wide enough that a picture that kept its ratio would not fill it as a stretched one does.
  const face = await box(key);
  expect(face.width).toBeGreaterThan(2 * face.height);
  await settled(on);
  // Long enough for one that moves to be seen away from where it starts.
  await on.waitForTimeout(700);
  return (await key.screenshot()).toString("base64");
}

/** The drawing of `name` with its animations taken out. */
function withoutAnimations(name: AnimatedSvg): string {
  const plain = svgStills[name].svg.replace(/<animate [^>]*\/>/g, "");
  expect(plain).not.toContain("<animate");
  return plain;
}

/** How far the still of `name` is, on a wide key, from the same drawing with its animations taken out. */
async function fromItsDrawing(page: Page, name: AnimatedSvg): Promise<number> {
  const plain = withoutAnimations(name);
  const still = await wideKey(page, svgImages(name));
  const other = await page.context().newPage();
  const drawn = await wideKey(other, { t1i0: svgUri(plain) });
  await other.close();
  return furthest(page, still, drawn);
}

/**
 * The most `fromItsDrawing` may give. Not 0: Chromium smooths the key's round corners a little differently
 * (3 of 255) over an image that has an animation, even one that does not move.
 */
const SAME_DRAWING = 8;

test("a stretched svg keeps its shape standing still", async ({ page }) => {
  expect(await fromItsDrawing(page, "stretched"), "from the drawing without its animation").toBeLessThanOrEqual(
    SAME_DRAWING,
  );
});

test("a still svg keeps its author's selectors", async ({ page }) => {
  expect(await fromItsDrawing(page, "nth-child"), "from the drawing without its animation").toBeLessThanOrEqual(
    SAME_DRAWING,
  );
});

test("an svg already on its way when it loads is held there", async ({ page }) => {
  // One second into the four its bar takes to go from 0 to 30: at 7.5.
  const there = withoutAnimations("negative-begin").replace('<rect width="10"', '<rect x="7.5" width="10"');
  expect(there).toContain('x="7.5"');
  const still = await wideKey(page, svgImages("negative-begin"));
  const other = await page.context().newPage();
  const drawn = await wideKey(other, { t1i0: svgUri(there) });
  await other.close();
  expect(await furthest(page, still, drawn), "from the bar drawn at 7.5").toBeLessThanOrEqual(SAME_DRAWING);
});

test("a still svg does not go on to the animation that follows its first", async ({ page }) => {
  // The control: by the time a key is captured the first animation is over, and the second one is seen.
  const moving = await wideKey(page, { t1i0: urisOf("chained").moving });
  const other = await page.context().newPage();
  const start = await wideKey(other, { t1i0: svgUri(withoutAnimations("chained")) });
  await other.close();
  expect(await furthest(page, moving, start), "the moving one, from where it starts").toBeGreaterThan(100);

  const still = await page.context().newPage();
  expect(await fromItsDrawing(still, "chained"), "the still, from where it starts").toBeLessThanOrEqual(SAME_DRAWING);
});

/** The seconds of work the page does in two, with `busy` as the panel background and this `motion`. */
async function workInTwoSeconds(context: BrowserContext, motion: "always" | "reduced"): Promise<number> {
  const page = await context.newPage();
  await installFakeBackend(page, {
    pages: [[game("browser", "Browser", 0, 0)]],
    panelBackgroundId: "t1i0",
    images: svgImages("busy"),
    motion,
  });
  await page.goto("/");
  const { moving, still } = urisOf("busy");
  await expect.poll(() => paintedBy(page.locator(".panel"))).toBe(motion === "always" ? moving : still);
  await settled(page);

  const session = await context.newCDPSession(page);
  await session.send("Performance.enable");
  const work = async () => {
    const { metrics } = await session.send("Performance.getMetrics");
    const total = metrics.find(({ name }) => name === "TaskDuration");
    if (!total) throw new Error("no TaskDuration");
    return total.value;
  };
  const before = await work();
  await page.waitForTimeout(2000);
  const spent = (await work()) - before;
  await page.close();
  return spent;
}

test("a still svg costs next to nothing beside the moving one", async ({ context }) => {
  const moving = await workInTwoSeconds(context, "always");
  // The control: a moving one is real work.
  expect(moving, "seconds of work of the moving one").toBeGreaterThan(0.01);

  const still = await workInTwoSeconds(context, "reduced");
  expect(still, `seconds of work of the still one, against ${moving} of the moving one`).toBeLessThan(moving / 10);
});

for (const name of ["smil", "css"] as const) {
  for (const { place, template, painter, shown } of PLACES) {
    test(`following the system an animated svg stands still: ${name}, ${place}`, async ({ page }) => {
      await page.emulateMedia({ reducedMotion: "reduce" });
      await installFakeBackend(page, { ...template("t1i0"), images: svgImages(name), motion: "system" });
      await page.goto("/");

      await expect.poll(() => paintedBy(painter(page))).toBe(urisOf(name).still);
      expect(await standsStill(page, shown(page)), "two captures 700 ms apart are equal").toBe(true);
    });
  }

  test(`motion back on, the svg plays again: ${name}`, async ({ page }) => {
    await installFakeBackend(page, {
      pages: [[{ ...game("browser", "Browser", 0, 0), imageId: "t1i0" }]],
      images: svgImages(name),
      motion: "reduced",
    });
    await page.goto("/");
    const key = page.getByRole("button", { name: "Browser" });
    await expect(key.locator("img")).toHaveAttribute("src", urisOf(name).still);
    expect(await standsStill(page, key), "still before the change").toBe(true);

    // The settings window sets it, and the panel asks for its view again.
    await page.evaluate(() =>
      (
        window as unknown as { __TAURI_INTERNALS__: { invoke: (cmd: string, args: unknown) => Promise<unknown> } }
      ).__TAURI_INTERNALS__.invoke("set_motion", { motion: "always" }),
    );
    await emitReadings(page, {});
    await expect(page.locator(".panel")).toHaveAttribute("data-motion", "always");
    await expect(key.locator("img")).toHaveAttribute("src", urisOf(name).moving);
    expect(await standsStill(page, key), "still after the change").toBe(false);
  });
}

test("a reload never shows it moving", async ({ page }) => {
  // Every source an `<img>` or an inline background has had since the page began, even for an instant.
  await page.addInitScript(() => {
    const painted: string[] = [];
    (window as unknown as { __plinthPainted: string[] }).__plinthPainted = painted;
    new MutationObserver((records) => {
      for (const record of records) if (record.oldValue !== null) painted.push(record.oldValue);
      for (const el of document.querySelectorAll("img[src], [style]")) {
        painted.push(el.getAttribute(el instanceof HTMLImageElement ? "src" : "style") ?? "");
      }
    }).observe(document, {
      subtree: true,
      childList: true,
      attributes: true,
      attributeFilter: ["src", "style"],
      attributeOldValue: true,
    });
  });
  const painted = (uri: string) =>
    page.evaluate(
      (sought) =>
        (window as unknown as { __plinthPainted: string[] }).__plinthPainted.filter((source) => source.includes(sought))
          .length,
      uri,
    );
  /** A template with `name` in every place an image goes. */
  const everywhere = (name: AnimatedSvg, id: string): FakeOptions => ({
    pages: [
      [
        { ...game("browser", "Browser", 0, 0), imageId: id },
        { ...game("map", "Map", 0, 1), iconId: id },
      ],
    ],
    backgrounds: [id],
    panelBackgroundId: id,
    images: svgImages(name, id),
  });
  /** Waits until every place of the template on screen paints `uri`. */
  const allPaint = async (uri: string) => {
    await expect(page.locator(".page-slide")).toHaveCount(1);
    for (const place of [
      page.getByRole("button", { name: "Browser" }).locator("img"),
      page.getByRole("button", { name: "Map" }).locator("img"),
      page.locator(".page-slide"),
      page.locator(".panel"),
    ]) {
      await expect.poll(() => paintedBy(place)).toBe(uri);
    }
  };

  await installFakeBackend(page, { ...everywhere("smil", "t1i0"), motion: "reduced" });
  await page.goto("/");
  await allPaint(urisOf("smil").still);
  await emitPanelChanged(page, everywhere("css", "t2i0"));
  await allPaint(urisOf("css").still);

  for (const name of ["smil", "css"] as const) {
    // The control: the observer did see the image.
    expect(await painted(urisOf(name).still), `${name}: the still is painted`).toBeGreaterThan(0);
    expect(await painted(urisOf(name).moving), `${name}: times the moving one was painted`).toBe(0);
  }
});

// --- How much the pictures move ---

/** `ANIMATED_GIF` with each frame shown for a second, as another image: what a slowed one is to the UI. */
const BALANCED_GIF = `data:image/gif;base64,${btoa(atob(ANIMATED_GIF.split(",")[1]).replaceAll("\x04\0\x32\0", "\x04\0\x64\0"))}`;

/** Sets how much the pictures move, as the settings window does. Rust tells the panel, which asks for its view again. */
const setMovingPictures = (page: Page, movingPictures: MovingPictures): Promise<unknown> =>
  page.evaluate(
    (args) =>
      (
        window as unknown as { __TAURI_INTERNALS__: { invoke: (cmd: string, args: unknown) => Promise<unknown> } }
      ).__TAURI_INTERNALS__.invoke("set_moving_pictures", args),
    { movingPictures },
  );

/** How many times the images were asked for. */
const imagesAsked = async (page: Page): Promise<number> =>
  (await calls(page)).filter(({ cmd }) => cmd === "template_images").length;

for (const { place, template, painter } of PLACES) {
  test(`the pictures change at once, and only the slowed ones are asked for: ${place}`, async ({ page }) => {
    expect(BALANCED_GIF).not.toBe(ANIMATED_GIF);
    const still = await drawnPng(page, 4);
    await installFakeBackend(page, {
      ...template("t1i0"),
      images: { t1i0: ANIMATED_GIF, "t1i0-balanced": BALANCED_GIF, "t1i0-still": still },
    });
    await page.goto("/");
    // As it is drawn, until another thing is chosen.
    await expect.poll(() => paintedBy(painter(page))).toBe(ANIMATED_GIF);
    let asked = await imagesAsked(page);
    const drawn = await painter(page).elementHandle();

    for (const [moving, uri, more] of [
      ["performance", still, 0],
      ["quality", ANIMATED_GIF, 0],
      ["balanced", BALANCED_GIF, 1],
      ["performance", still, 0],
      ["balanced", BALANCED_GIF, 1],
      ["quality", ANIMATED_GIF, 0],
    ] as const) {
      await setMovingPictures(page, moving);
      await expect.poll(() => paintedBy(painter(page)), moving).toBe(uri);
      // How the pages move is another choice.
      await expect(page.locator(".panel")).toHaveAttribute("data-motion", "always");
      // The template is not loaded again: what painted it is still there.
      expect(await drawn!.evaluate((element) => element.isConnected), moving).toBe(true);
      // They are megabytes: only those that were not there bring them again.
      asked += more;
      await expect.poll(() => imagesAsked(page), moving).toBe(asked);
    }
  });

  test(`what cannot be slowed moves with Balanced, and stands still with Performance: ${place}`, async ({ page }) => {
    await installFakeBackend(page, { ...template("t1i0"), images: svgImages("smil"), movingPictures: "balanced" });
    await page.goto("/");
    await expect.poll(() => paintedBy(painter(page))).toBe(urisOf("smil").moving);
    expect(await standsStill(page, painter(page)), "still with Balanced").toBe(false);

    await setMovingPictures(page, "performance");
    await expect.poll(() => paintedBy(painter(page))).toBe(urisOf("smil").still);
    expect(await standsStill(page, painter(page)), "still with Performance").toBe(true);
  });

  test(`with reduce motion it stands still, whatever is chosen: ${place}`, async ({ page }) => {
    const still = await drawnPng(page, 4);
    await installFakeBackend(page, {
      ...template("t1i0"),
      images: { t1i0: ANIMATED_GIF, "t1i0-balanced": BALANCED_GIF, "t1i0-still": still },
      motion: "reduced",
    });
    await page.goto("/");
    for (const moving of ["balanced", "performance", "quality"] as const) {
      await setMovingPictures(page, moving);
      await painted(page);
      expect(await paintedBy(painter(page)), moving).toBe(still);
    }
  });
}

/** Until the page has been painted a few times: what a change brings is on it. */
const painted = (page: Page): Promise<void> =>
  page.evaluate(async () => {
    for (let frame = 0; frame < 4; frame += 1) await new Promise((done) => requestAnimationFrame(done));
  });

test("a held key and a loop go on when the pictures change, and their light does not begin again", async ({ page }) => {
  await installFakeBackend(page, {
    pages: [[hold("run", "Run", 0, 0), loopButton("farm", "Farm", 0, 1), { ...game("map", "Map", 0, 2), imageId: "t1i0" }]],
    loops: { farm: 1000 },
    images: { t1i0: ANIMATED_GIF, "t1i0-balanced": BALANCED_GIF, "t1i0-still": await drawnPng(page, 4) },
  });
  await page.goto("/");
  const [run, farm] = [page.getByRole("button", { name: "Run" }), page.getByRole("button", { name: "Farm" })];
  await run.click();
  await farm.click();
  await expect(run).toHaveAttribute("data-active", "hold");
  await expect(farm).toHaveAttribute("data-active", "loop");
  /** When each animation of the loop's key began. */
  const began = () =>
    farm.evaluate(async (key) => {
      const pulses = key.getAnimations({ subtree: true }).filter((each) => each instanceof CSSAnimation);
      await Promise.all(pulses.map((pulse) => pulse.ready));
      return pulses.map((pulse) => pulse.startTime);
    });
  const before = await began();
  expect(before.length, "the light of the loop moves").toBeGreaterThan(0);
  const sent = async () => (await calls(page)).filter(({ cmd }) => /press|touch/.test(cmd)).length;
  const presses = await sent();

  const picture = page.getByRole("button", { name: "Map" }).locator("img");
  for (const [moving, uri] of [["balanced", BALANCED_GIF], ["quality", ANIMATED_GIF]] as const) {
    await setMovingPictures(page, moving);
    await expect(picture).toHaveAttribute("src", uri);
    await expect(run).toHaveAttribute("data-active", "hold");
    await expect(farm).toHaveAttribute("data-active", "loop");
    expect(await began(), moving).toEqual(before);
  }
  expect(await sent()).toBe(presses);
});
