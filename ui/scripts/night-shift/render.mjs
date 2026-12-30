// Draws the images of the built-in `desktop/`, `bundled-templates/desktop/images/`, from
// `drawing.mjs`: each a still WebP, as its loop is when it starts.
//
//   node ui/scripts/night-shift/render.mjs [--write] [name…]
//
// It draws the ones named, such as `cabin`, or all of them. By default it writes to
// `.scratch/night-shift/`; `--write` writes the template's own. It draws with the Chromium of
// Playwright and encodes with `cwebp`, of libwebp 1.6, which has to be on the PATH: another version of
// either may give other bytes. Neither the build nor the tests run it. Then the fixtures of the
// template are written again:
//
//   PLINTH_UPDATE_FIXTURES=1 cargo test -p plinth-tauri --test generated

import { spawnSync } from "node:child_process";
import { mkdirSync, statSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

import { chromium } from "@playwright/test";

import { PICTURES } from "./drawing.mjs";

const ROOT = join(dirname(fileURLToPath(import.meta.url)), "../../..");
const IMAGES = join(ROOT, "crates/plinth-tauri/bundled-templates/desktop/images");
const QUALITY = 80;

const fail = (why) => {
  console.error(why);
  process.exit(1);
};

const args = process.argv.slice(2);
const named = args.filter((arg) => arg !== "--write");
const unknown = named.filter((name) => !Object.hasOwn(PICTURES, name));
if (unknown.length > 0) {
  fail(`No picture is called ${unknown.join(", ")}. There are: ${Object.keys(PICTURES).join(", ")}`);
}
if (spawnSync("cwebp", ["-version"]).status !== 0) {
  fail("`cwebp` is not on the PATH. It comes with libwebp: https://developers.google.com/speed/webp/download");
}

const folder = args.includes("--write") ? IMAGES : join(ROOT, ".scratch/night-shift");
mkdirSync(folder, { recursive: true });
const browser = await chromium.launch();
try {
  for (const name of named.length > 0 ? named : Object.keys(PICTURES)) {
    const svg = PICTURES[name];
    const [width, height] = /width="(\d+)" height="(\d+)"/.exec(svg).slice(1).map(Number);
    const page = await browser.newPage({ viewport: { width, height } });
    await page.setContent(`<body style="margin:0">${svg}</body>`);
    await page.evaluate(() => {
      for (const animation of document.getAnimations()) {
        animation.pause();
        animation.currentTime = 0;
      }
    });
    const png = await page.screenshot();
    await page.close();
    const file = join(folder, `${name}.webp`);
    const { status, stderr } = spawnSync("cwebp", ["-quiet", "-q", `${QUALITY}`, "-o", file, "--", "-"], { input: png });
    if (status !== 0) throw new Error(`cwebp could not write ${name}: ${stderr}`);
    console.log(`${file}: ${width} × ${height}, ${statSync(file).size} bytes`);
  }
} finally {
  await browser.close();
}
