// Renders SVG icons copied into assets/icons/ to the PNG files of the built-in
// templates, with the Chromium Playwright installs. Each job renders the icons
// of one template:
//
//   pnpm --dir ui icons             # every job
//   pnpm --dir ui icons v-rising    # only the jobs named
//
// - `desktop`: every Lucide icon of assets/icons/lucide/, 128×128, to
//   bundled-templates/desktop/icons/.
// - `v-rising`: the icons of the manifest ui/scripts/icons/v-rising.json
//   (PNG name -> `game-icons/<author>/<name>` or `lucide/<name>`), 256×256, to
//   bundled-templates/v-rising/icons/.
//
// Each icon becomes a PNG with a transparent background, drawn in the default
// `color.button.text` (#e6e8f0). The PNG files are committed; the test suite
// only checks them and never runs this.
import { mkdirSync, readdirSync, readFileSync, writeFileSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { crc32, deflateSync, inflateSync } from "node:zlib";

const COLOR = "#e6e8f0";

const repo = resolve(dirname(fileURLToPath(import.meta.url)), "..", "..");
const icons = join(repo, "assets", "icons");
const bundled = join(repo, "crates", "plinth-tauri", "bundled-templates");

/** The SVG of a Lucide icon, `size` pixels wide and high, stroked in `color`. */
export function sizedSvg(svg, size, color) {
  return svg
    .replace(/\swidth="24"/, ` width="${size}"`)
    .replace(/\sheight="24"/, ` height="${size}"`)
    .replaceAll("currentColor", color);
}

/**
 * The SVG of a game-icons.net icon, `size` pixels wide and high, filled in `color`: without the
 * black square it is drawn on, and with the white of its shape in `color`.
 */
export function gameIconSvg(svg, size, color) {
  return svg
    .replace('<path d="M0 0h512v512H0z"/>', "")
    .replaceAll('fill="#fff"', `fill="${color}"`)
    .replace(/^<svg /, `<svg width="${size}" height="${size}" `);
}

/** How each source folder of assets/icons/ turns its SVG into the one to render. */
const adapters = { lucide: sizedSvg, "game-icons": gameIconSvg };

/**
 * The jobs: for each, the folder its PNG files go to, their size, and the icons it renders, as
 * PNG name -> source, a path below assets/icons/ without `.svg` whose first folder picks the
 * adapter.
 */
export const jobs = {
  desktop: {
    to: join(bundled, "desktop", "icons"),
    size: 128,
    icons: () =>
      Object.fromEntries(
        readdirSync(join(icons, "lucide"))
          .filter((name) => name.endsWith(".svg"))
          .sort()
          .map((name) => [name.replace(/\.svg$/, ".png"), `lucide/${name.replace(/\.svg$/, "")}`]),
      ),
  },
  "v-rising": {
    to: join(bundled, "v-rising", "icons"),
    size: 256,
    icons: () => JSON.parse(readFileSync(join(repo, "ui", "scripts", "icons", "v-rising.json"), "utf8")),
  },
};

/** The SVG of `source` ready to render at `size`. */
function svgOf(source, size) {
  const adapter = adapters[source.split("/")[0]];
  if (!adapter) throw new Error(`no adapter for ${source}`);
  return adapter(readFileSync(join(icons, `${source}.svg`), "utf8"), size, COLOR);
}

/**
 * The same PNG with its pixels compressed at the highest zlib level, in one IDAT chunk: smaller,
 * and the same bytes for the same picture whatever compression the browser used.
 */
export function repack(png) {
  const chunk = (type, data) => {
    const length = Buffer.alloc(4);
    length.writeUInt32BE(data.length);
    const crc = Buffer.alloc(4);
    crc.writeUInt32BE(crc32(Buffer.concat([Buffer.from(type, "latin1"), data])));
    return Buffer.concat([length, Buffer.from(type, "latin1"), data, crc]);
  };
  let header;
  const pixels = [];
  for (let at = 8; at < png.length; ) {
    const length = png.readUInt32BE(at);
    const type = png.toString("latin1", at + 4, at + 8);
    const data = png.subarray(at + 8, at + 8 + length);
    if (type === "IHDR") header = data;
    if (type === "IDAT") pixels.push(data);
    at += 12 + length;
  }
  const raw = inflateSync(Buffer.concat(pixels));
  return Buffer.concat([
    png.subarray(0, 8),
    chunk("IHDR", header),
    chunk("IDAT", deflateSync(raw, { level: 9 })),
    chunk("IEND", Buffer.alloc(0)),
  ]);
}

async function render(browser, { to, size, icons: list }) {
  mkdirSync(to, { recursive: true });
  const page = await browser.newPage({ viewport: { width: size, height: size }, deviceScaleFactor: 1 });
  try {
    for (const [png, source] of Object.entries(list())) {
      await page.setContent(
        `<!doctype html><html><body style="margin:0;background:transparent">${svgOf(source, size)}</body></html>`,
      );
      const out = join(to, png);
      const shot = await page.locator("svg").screenshot({ omitBackground: true });
      writeFileSync(out, repack(shot));
      process.stdout.write(`${out}\n`);
    }
  } finally {
    await page.close();
  }
}

async function main(names) {
  const unknown = names.filter((name) => !(name in jobs));
  if (unknown.length > 0) {
    throw new Error(`unknown job ${unknown.join(", ")}: the jobs are ${Object.keys(jobs).join(", ")}`);
  }
  const { chromium } = await import("playwright");
  const browser = await chromium.launch();
  try {
    for (const name of names.length > 0 ? names : Object.keys(jobs)) {
      await render(browser, jobs[name]);
    }
  } finally {
    await browser.close();
  }
}

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  await main(process.argv.slice(2));
}
