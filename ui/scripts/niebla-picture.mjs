// Draws `docs/images/niebla.jpg`, the picture of a panel the README opens with: the reference
// template `niebla` in full screen on a display of 1920 × 480, from the story of it that stands
// still. By default it writes to `.scratch/niebla.jpg`; `--write` writes the README's own.
//
//   pnpm --dir ui build-storybook
//   node ui/scripts/niebla-picture.mjs [--write]
//
// It draws with the Chromium of Playwright and the fonts of this computer, so another one may give
// other bytes.

import { existsSync, mkdirSync, readFileSync, statSync } from "node:fs";
import { createServer } from "node:http";
import { dirname, extname, join, normalize } from "node:path";
import { fileURLToPath } from "node:url";

import { chromium } from "@playwright/test";

const ROOT = join(dirname(fileURLToPath(import.meta.url)), "../..");
const STORYBOOK = join(ROOT, "ui/storybook-static");
const STORY = "views-panel--niebla-stands-still";
const QUALITY = 88;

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

if (!existsSync(join(STORYBOOK, "iframe.html"))) {
  console.error("There is no built Storybook. Build it first: pnpm --dir ui build-storybook");
  process.exit(1);
}

const out = join(ROOT, process.argv.includes("--write") ? "docs/images/niebla.jpg" : ".scratch/niebla.jpg");
mkdirSync(dirname(out), { recursive: true });

const server = await serve();
const browser = await chromium.launch();
try {
  const page = await browser.newPage({ viewport: { width: 2000, height: 560 } });
  await page.goto(`http://127.0.0.1:${server.address().port}/iframe.html?id=${STORY}&viewMode=story`);
  const panel = page.locator(".panel[data-side]");
  await panel.waitFor();
  await page.evaluate(async () => {
    await document.fonts.ready;
    // The pictures in the keys, and the one behind the panel, which no element loads.
    const behind = getComputedStyle(document.querySelector(".panel[data-side]")).backgroundImage.slice(5, -2);
    const pictures = [...document.querySelectorAll(".panel img")].map((img) => img.decode());
    const background = Object.assign(new Image(), { src: behind });
    await Promise.all([...pictures, background.decode()]);
    await new Promise((done) => requestAnimationFrame(() => requestAnimationFrame(done)));
  });
  await panel.screenshot({ path: out, type: "jpeg", quality: QUALITY, animations: "disabled" });
} finally {
  await browser.close();
  server.close();
}
console.log(`${out}: ${Math.round(statSync(out).size / 1000)} KB`);
