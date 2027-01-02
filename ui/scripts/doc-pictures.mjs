// Draws the pictures of the docs, `docs/images/`, each from a story of the interface as it is now:
//
// - `niebla.jpg`, the panel the README opens with: the reference template `niebla` in full screen
//   on a display of 1920 × 480;
// - `desktop.png`, the built-in `desktop/` in the window;
// - `settings.png`, Plinth settings with the panel on a touch screen;
// - `import.png`, the window that imports a Stream Deck profile.
//
//   pnpm --dir ui build-storybook
//   node ui/scripts/doc-pictures.mjs [--write] [name…]
//
// It draws the ones named, such as `settings`, or all of them. By default it writes to `.scratch/`;
// `--write` writes the docs' own. It draws with the Chromium of Playwright and the fonts of this
// computer, so another one may give other bytes. The PNG have 256 colours at most (`palette-png.mjs`): with all of
// theirs they would weigh three times as much.

import { existsSync, mkdirSync, readFileSync, statSync, writeFileSync } from "node:fs";
import { createServer } from "node:http";
import { dirname, extname, join, normalize } from "node:path";
import { fileURLToPath } from "node:url";

import { chromium } from "@playwright/test";

import { palettePng } from "./palette-png.mjs";
import { SETTINGS_PICTURE } from "./settings-picture.mjs";

const ROOT = join(dirname(fileURLToPath(import.meta.url)), "../..");
const STORYBOOK = join(ROOT, "ui/storybook-static");

/**
 * Each picture: its story, what of it is drawn, and how. A window, small and with thin text, is
 * drawn at twice its size. One that `opens` with a size grows from it to what its page asks for, as the window
 * does, which has to be `size`.
 */
const PICTURES = {
  niebla: { story: "views-panel--niebla-stands-still", part: ".panel[data-side]", type: "jpeg", quality: 88 },
  desktop: { story: "views-panel--desktop", part: ".panel[data-side]", type: "png", scale: 2 },
  settings: { story: "views-settingsview--with-a-touch-screen", part: "main", type: "png", scale: 2, opens: { width: 1040, height: 660 }, size: SETTINGS_PICTURE },
  import: { story: "views-importview--losses-and-changes", part: "main", type: "png", scale: 2 },
};

const TYPES = {
  ".html": "text/html",
  ".js": "text/javascript",
  ".css": "text/css",
  ".json": "application/json",
  ".svg": "image/svg+xml",
};

/** The built Storybook on a free port of this computer: a page opened as a file loads no modules. */
function serve() {
  const server = createServer((request, response) => {
    const path = join(STORYBOOK, normalize(decodeURIComponent(new URL(request.url, "http://localhost").pathname)));
    if (!existsSync(path) || !statSync(path).isFile()) {
      response.writeHead(404).end();
      return;
    }
    response.writeHead(200, { "content-type": TYPES[extname(path)] ?? "application/octet-stream" });
    response.end(readFileSync(path));
  });
  return new Promise((resolve) => server.listen(0, "127.0.0.1", () => resolve(server)));
}

/** Waits, in the page, for what a picture shows: the fonts and every image, the ones behind an element too. */
async function drawn() {
  await document.fonts.ready;
  const behind = [...document.querySelectorAll("*")]
    .map((element) => /^url\("(data:[^"]+)"\)$/.exec(getComputedStyle(element).backgroundImage)?.[1])
    .filter(Boolean)
    .map((src) => Object.assign(new Image(), { src }));
  await Promise.all([...document.images, ...behind].map((image) => image.decode()));
  await new Promise((done) => requestAnimationFrame(() => requestAnimationFrame(done)));
}

/** Gives, in the page, the size of the PNG `base64` and its pixels, as RGBA. */
async function read(base64) {
  const image = Object.assign(new Image(), { src: `data:image/png;base64,${base64}` });
  await image.decode();
  const { width, height } = image;
  const context = new OffscreenCanvas(width, height).getContext("2d");
  context.drawImage(image, 0, 0);
  const reader = new FileReader();
  await new Promise((done) => {
    reader.onload = done;
    reader.readAsDataURL(new Blob([context.getImageData(0, 0, width, height).data]));
  });
  return { width, height, pixels: reader.result.slice(reader.result.indexOf(",") + 1) };
}

const args = process.argv.slice(2);
const names = args.filter((arg) => arg !== "--write");
const unknown = names.filter((name) => !Object.hasOwn(PICTURES, name));
if (unknown.length > 0) {
  console.error(`No picture is called ${unknown.join(", ")}. There are: ${Object.keys(PICTURES).join(", ")}`);
  process.exit(1);
}
if (!existsSync(join(STORYBOOK, "iframe.html"))) {
  console.error("There is no built Storybook. Build it first: pnpm --dir ui build-storybook");
  process.exit(1);
}

const folder = join(ROOT, args.includes("--write") ? "docs/images" : ".scratch");
mkdirSync(folder, { recursive: true });

const server = await serve();
const browser = await chromium.launch();
try {
  for (const name of names.length > 0 ? names : Object.keys(PICTURES)) {
    const { story, part, type, quality, scale = 1, opens, size } = PICTURES[name];
    const page = await browser.newPage({ viewport: opens ?? { width: 2000, height: 760 }, deviceScaleFactor: scale });
    await page.goto(`http://127.0.0.1:${server.address().port}/iframe.html?id=${story}&viewMode=story`);
    // The story is played too: once it has, what it shows is there to stay.
    await page.waitForFunction(() => document.body.classList.contains("sb-show-main"));
    await page.locator(part).first().waitFor();
    await page.waitForLoadState("networkidle");
    await page.evaluate(drawn);
    if (opens !== undefined) {
      // It asks for it a few pictures after the last thing that changed in it.
      await page.waitForTimeout(500);
      const { width, height } = await page.locator(part).first().boundingBox();
      if (width !== size.width || height !== size.height) {
        throw new Error(`${name} opens at ${width} × ${height}: write it in ui/scripts/settings-picture.mjs`);
      }
      await page.setViewportSize({ width: 2000, height: 760 });
      await page.evaluate(drawn);
    }
    const path = join(folder, `${name}.${type === "jpeg" ? "jpg" : type}`);
    const picture = await page.locator(part).first().screenshot({ type, quality, animations: "disabled" });
    if (type === "png") {
      const { width, height, pixels } = await page.evaluate(read, picture.toString("base64"));
      writeFileSync(path, palettePng(width, height, Buffer.from(pixels, "base64")));
    } else {
      writeFileSync(path, picture);
    }
    await page.close();
    console.log(`${path}: ${Math.round(statSync(path).size / 1000)} KB`);
  }
} finally {
  await browser.close();
  server.close();
}
