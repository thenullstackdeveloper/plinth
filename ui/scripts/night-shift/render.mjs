// Draws the images of the built-in `desktop/`, `bundled-templates/desktop/images/`, from
// `drawing.mjs`: a still WebP of each, or an animated one of those that move (`LOOPS`). The two
// glasses of its meters go in the folder of their widget, `widgets/performance-meter/`.
//
//   node ui/scripts/night-shift/render.mjs [--write] [name…]
//
// It draws the ones named, such as `cabin`, or all of them. By default it writes to
// `.scratch/night-shift/`; `--write` writes the template's own. It draws with the Chromium of
// Playwright and encodes with `cwebp`, `webpmux` and `img2webp`, of libwebp 1.6, which have to be on
// the PATH: another version of any of them may give other bytes. Neither the build nor the tests run
// it. Then the fixtures of the template are written again:
//
//   PLINTH_UPDATE_FIXTURES=1 cargo test -p plinth-tauri --test generated --test night_shift

import { spawnSync } from "node:child_process";
import { mkdirSync, mkdtempSync, rmSync, statSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

import { chromium } from "@playwright/test";

import { folderOf, LOOPS, PICTURES } from "./drawing.mjs";

const ROOT = join(dirname(fileURLToPath(import.meta.url)), "../../..");
const TEMPLATE = join(ROOT, "crates/plinth-tauri/bundled-templates/desktop");
const SCRATCH = join(ROOT, ".scratch/night-shift");
const STILL_QUALITY = 80;
const MOVING_QUALITY = 60;

/** Fifteen frames a second, each shown for whole milliseconds. */
const FRAMES_A_SECOND = 15;
const FRAME_MS = 67;
/** The pictures that only change once a second. */
const ONCE_A_SECOND = ["games", "windows"];
const SECOND_MS = 1005;

/**
 * The second of its loop a picture starts at, 0 if it is not here. The first frame is all that is seen
 * with Reduce motion: at 7 the cassette hangs straight, the mug steams, the dust is in the air, every
 * light is on and there is no lightning.
 */
const STARTS = { cabin: 7 };

/** The side of the squares that are painted again when they change, in pixels: a block of a WebP. */
const BLOCK = 8;
/** How much a channel may differ from what is on screen without being painted again. */
const SAME = 8;

const TOOLS = ["cwebp", "webpmux", "img2webp"];

const fail = (why) => {
  console.error(why);
  process.exit(1);
};

/** Runs a tool of libwebp. It reads files: Node can stop for ever giving a large input to one. */
const run = (tool, args) => {
  const { status, stderr, error } = spawnSync(tool, args);
  if (status !== 0) throw new Error(`${tool} failed: ${error ?? stderr}`);
};

/** The pixels of `png`, as RGBA. The browser of `page` reads them. */
async function pixelsOf(page, png) {
  const read = await page.evaluate(async (data) => {
    const bytes = Uint8Array.from(atob(data), (letter) => letter.charCodeAt(0));
    const bitmap = await createImageBitmap(new Blob([bytes], { type: "image/png" }), { colorSpaceConversion: "none" });
    const context = new OffscreenCanvas(bitmap.width, bitmap.height).getContext("2d", { willReadFrequently: true });
    context.drawImage(bitmap, 0, 0);
    const { data: pixels } = context.getImageData(0, 0, bitmap.width, bitmap.height);
    const reader = new FileReader();
    await new Promise((done) => {
      reader.onload = done;
      reader.readAsDataURL(new Blob([pixels]));
    });
    return reader.result.slice(reader.result.indexOf(",") + 1);
  }, png.toString("base64"));
  return Buffer.from(read, "base64");
}

/** RGBA pixels as a PAM, which `cwebp` reads. */
const pam = (width, height, pixels) =>
  Buffer.concat([Buffer.from(`P7\nWIDTH ${width}\nHEIGHT ${height}\nDEPTH 4\nMAXVAL 255\nTUPLTYPE RGB_ALPHA\nENDHDR\n`), pixels]);

/**
 * What each frame of an animation of `width` × `height` paints: only the blocks that change, on
 * transparent, as `img2webp` does, but for one thing. The frame after every third one paints again,
 * whole and opaque, the box the third painted. So the thirds can be left out, for ten frames a second,
 * and the rest look the same. The first frame, which comes after the last, is a whole one.
 *
 * What is transparent has a colour too, which a WebP mixes into the edge of the block beside it: black
 * there would draw a dark frame around each. So a block that touches one of those painted has the mean
 * colour of what is there, and the rest that of the whole picture, which weighs next to nothing.
 *
 * Give it the pixels of each frame in order; it gives `{ x, y, width, height, pixels, opaque }`.
 */
function painter(width, height) {
  const across = Math.ceil(width / BLOCK);
  const down = Math.ceil(height / BLOCK);
  const stride = width * 4;
  // What is on screen with every frame, and what would be without the thirds.
  let all;
  let without;
  let plain;
  // The box of the third just painted.
  let left = null;
  let index = 0;

  const alike = (now, then, column, row) => {
    const from = column * BLOCK * 4;
    const to = Math.min(from + BLOCK * 4, stride);
    for (let y = row * BLOCK; y < Math.min((row + 1) * BLOCK, height); y++) {
      for (let at = y * stride + from; at < y * stride + to; at++) {
        if (Math.abs(now[at] - then[at]) > SAME) return false;
      }
    }
    return true;
  };

  /** The mean colour of the pixels of `now` in a box. */
  const mean = (now, x, y, w, h) => {
    const sums = [0, 0, 0];
    for (let line = y; line < y + h; line++) {
      for (let at = line * stride + x * 4; at < line * stride + (x + w) * 4; at += 4) {
        for (let channel = 0; channel < 3; channel++) sums[channel] += now[at + channel];
      }
    }
    return sums.map((sum) => Math.round(sum / (w * h)));
  };

  return (now) => {
    const third = index++ % 3 === 2;
    if (!all) {
      all = Buffer.from(now);
      without = Buffer.from(now);
      plain = mean(now, 0, 0, width, height);
      return { x: 0, y: 0, width, height, pixels: now, opaque: true };
    }
    const changed = [];
    for (let row = 0; row < down; row++) {
      for (let column = 0; column < across; column++) {
        if (!alike(now, all, column, row) || (!third && !alike(now, without, column, row))) changed.push([column, row]);
      }
    }
    const opaque = left !== null;
    // In blocks. With nothing to paint a frame still needs a box: the first block, transparent.
    const box = left ?? (changed.length > 0 ? [across, down, 0, 0] : [0, 0, 1, 1]);
    for (const [column, row] of changed) {
      box[0] = Math.min(box[0], column);
      box[1] = Math.min(box[1], row);
      box[2] = Math.max(box[2], column + 1);
      box[3] = Math.max(box[3], row + 1);
    }
    const [x, y] = [box[0] * BLOCK, box[1] * BLOCK];
    const [w, h] = [Math.min(box[2] * BLOCK, width) - x, Math.min(box[3] * BLOCK, height) - y];
    const pixels = Buffer.alloc(w * h * 4, Buffer.from([...plain, 0]));
    /** Paints the rows `from` to `to` of the columns `first` to `last`, in pixels. */
    const paint = (first, last, from, to) => {
      for (let line = from; line < to; line++) {
        const [start, end] = [line * stride + first * 4, line * stride + last * 4];
        now.copy(pixels, ((line - y) * w + first - x) * 4, start, end);
        now.copy(all, start, start, end);
        if (!third) now.copy(without, start, start, end);
      }
    };
    if (opaque) {
      paint(x, x + w, y, y + h);
    } else {
      const beside = new Set();
      for (const [column, row] of changed) {
        for (let r = Math.max(row - 1, box[1]); r < Math.min(row + 2, box[3]); r++) {
          for (let c = Math.max(column - 1, box[0]); c < Math.min(column + 2, box[2]); c++) beside.add(r * across + c);
        }
      }
      for (const block of beside) {
        const [first, from] = [(block % across) * BLOCK, Math.floor(block / across) * BLOCK];
        const [wide, high] = [Math.min(BLOCK, width - first), Math.min(BLOCK, height - from)];
        const clear = Buffer.from([...mean(now, first, from, wide, high), 0]);
        for (let line = from; line < from + high; line++) {
          const start = ((line - y) * w + first - x) * 4;
          pixels.fill(clear, start, start + wide * 4);
        }
      }
      for (const [column, row] of changed) {
        paint(column * BLOCK, Math.min((column + 1) * BLOCK, width), row * BLOCK, Math.min((row + 1) * BLOCK, height));
      }
    }
    left = third ? box : null;
    return { x, y, width: w, height: h, pixels, opaque };
  };
}

const args = process.argv.slice(2);
const named = args.filter((arg) => arg !== "--write");
const unknown = named.filter((name) => !Object.hasOwn(PICTURES, name));
if (unknown.length > 0) {
  fail(`No picture is called ${unknown.join(", ")}. There are: ${Object.keys(PICTURES).join(", ")}`);
}
const missing = TOOLS.filter((tool) => spawnSync(tool, ["-version"]).error);
if (missing.length > 0) {
  fail(`Not on the PATH: ${missing.join(", ")}. They come with libwebp: https://developers.google.com/speed/webp/download`);
}

const isWritten = args.includes("--write");
mkdirSync(SCRATCH, { recursive: true });
const frames = mkdtempSync(join(SCRATCH, "frames-"));
const browser = await chromium.launch();
try {
  for (const name of named.length > 0 ? named : Object.keys(PICTURES)) {
    const svg = PICTURES[name];
    const [width, height] = /width="(\d+)" height="(\d+)"/.exec(svg).slice(1).map(Number);
    const page = await browser.newPage({ viewport: { width, height } });
    await page.setContent(`<body style="margin:0">${svg}</body>`);
    /** The picture at a millisecond of its loop, as a PNG. */
    const at = async (ms) => {
      await page.evaluate((time) => {
        for (const animation of document.getAnimations()) {
          animation.pause();
          animation.currentTime = time;
        }
      }, ms);
      return page.screenshot();
    };
    const file = join(isWritten ? join(TEMPLATE, folderOf(name)) : SCRATCH, `${name}.webp`);
    const start = (STARTS[name] ?? 0) * 1000;
    if (!Object.hasOwn(LOOPS, name)) {
      const png = join(frames, `${name}.png`);
      writeFileSync(png, await at(start));
      run("cwebp", ["-quiet", "-q", `${STILL_QUALITY}`, "-o", file, "--", png]);
    } else if (ONCE_A_SECOND.includes(name)) {
      const pngs = [];
      for (let second = 0; second < LOOPS[name]; second++) {
        pngs.push(join(frames, `${name}-${second}.png`));
        writeFileSync(pngs.at(-1), await at(start + second * 1000));
      }
      run("img2webp", ["-loop", "0", "-lossy", "-q", `${MOVING_QUALITY}`, "-m", "4", "-d", `${SECOND_MS}`, ...pngs, "-o", file]);
    } else {
      const paint = painter(width, height);
      const parts = [];
      for (let index = 0; index < LOOPS[name] * FRAMES_A_SECOND; index++) {
        const png = await at(start + (index * 1000) / FRAMES_A_SECOND);
        const painted = paint(await pixelsOf(page, png));
        const part = join(frames, `${name}-${index}.webp`);
        const drawn = join(frames, "frame.pam");
        writeFileSync(drawn, pam(painted.width, painted.height, painted.pixels));
        run("cwebp", ["-quiet", "-q", `${MOVING_QUALITY}`, "-m", "4", "-alpha_q", "100", "-exact", "-o", part, "--", drawn]);
        // Its place, that it stays there for the next one, and whether what was under it is seen.
        parts.push("-frame", part, `+${FRAME_MS}+${painted.x}+${painted.y}+0${painted.opaque ? "-b" : "+b"}`);
      }
      run("webpmux", [...parts, "-loop", "0", "-o", file]);
    }
    await page.close();
    console.log(`${file}: ${width} × ${height}, ${statSync(file).size} bytes`);
  }
} finally {
  await browser.close();
  rmSync(frames, { recursive: true, force: true });
}
