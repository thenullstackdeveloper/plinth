// Renders the Lucide icons of assets/icons/lucide/ to the PNG files the
// built-in `desktop/` template uses, with the Chromium Playwright installs:
//
//   pnpm --dir ui icons
//
// Each icon becomes a 128×128 PNG with a transparent background, drawn in the
// default `color.button.text` (#e6e8f0). The PNG files are committed; the test
// suite only checks them and never runs this.
import { mkdirSync, readdirSync, readFileSync, writeFileSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { crc32, deflateSync, inflateSync } from "node:zlib";

import { chromium } from "playwright";

const SIZE = 128;
const COLOR = "#e6e8f0";

const repo = resolve(dirname(fileURLToPath(import.meta.url)), "..", "..");
const from = join(repo, "assets", "icons", "lucide");
const to = join(repo, "crates", "plinth-tauri", "bundled-templates", "desktop", "icons");

/** The SVG of a Lucide icon, `size` pixels wide and high, stroked in `color`. */
export function sizedSvg(svg, size, color) {
  return svg
    .replace(/\swidth="24"/, ` width="${size}"`)
    .replace(/\sheight="24"/, ` height="${size}"`)
    .replaceAll("currentColor", color);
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

async function main() {
  const names = readdirSync(from)
    .filter((name) => name.endsWith(".svg"))
    .sort();
  mkdirSync(to, { recursive: true });
  const browser = await chromium.launch();
  try {
    const page = await browser.newPage({ viewport: { width: SIZE, height: SIZE }, deviceScaleFactor: 1 });
    for (const name of names) {
      const svg = sizedSvg(readFileSync(join(from, name), "utf8"), SIZE, COLOR);
      await page.setContent(
        `<!doctype html><html><body style="margin:0;background:transparent">${svg}</body></html>`,
      );
      const out = join(to, name.replace(/\.svg$/, ".png"));
      const png = await page.locator("svg").screenshot({ omitBackground: true });
      writeFileSync(out, repack(png));
      process.stdout.write(`${out}\n`);
    }
  } finally {
    await browser.close();
  }
}

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  await main();
}
