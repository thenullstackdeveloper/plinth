// Turns a drawing, an SVG, into the WebP of a template: a still one, one that changes once a second, or one
// that moves at fifteen frames a second and can be slowed to ten. It draws with a page of the Chromium of
// Playwright and encodes with `cwebp`, `webpmux` and `img2webp`, of libwebp 1.6, which have to be on the
// PATH: another version of any of them may give other bytes.

import { spawnSync } from "node:child_process";
import { mkdirSync, mkdtempSync, rmSync, statSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

import { chromium } from "@playwright/test";

const ROOT = join(dirname(fileURLToPath(import.meta.url)), "../../..");
const STILL_QUALITY = 80;
const MOVING_QUALITY = 60;

/** Fifteen frames a second, each shown for whole milliseconds. */
const FRAMES_A_SECOND = 15;
const FRAME_MS = 67;
/** How long each frame of a picture that only changes once a second is shown. */
const SECOND_MS = 1005;

/** The side of the squares that are painted again when they change, in pixels: a block of a WebP. */
const BLOCK = 8;
/** How much a channel may differ from what is on screen without being painted again. */
const SAME = 8;

const TOOLS = ["cwebp", "webpmux", "img2webp"];

/** Runs a tool of libwebp. It reads files: Node can stop for ever giving a large input to one. */
const run = (tool, args) => {
  const { status, stderr, error } = spawnSync(tool, args);
  if (status !== 0) throw new Error(`${tool} failed: ${error ?? stderr}`);
};

/** The pixels of `png`, as RGBA. The browser of `page` reads them. */
export async function pixelsOf(page, png) {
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
export function painter(width, height) {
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

/**
 * What each frame of a picture that lets see what is behind it paints. Over what is there nothing can be
 * rubbed out, so a frame takes the place of all its box, the smallest with what changes; after every third
 * one, with what that one touched too, so that the thirds can be left out. It gives the same as `painter`.
 */
export function clearPainter(width, height) {
  let all;
  let without;
  let left = null;
  let index = 0;

  /** Whether a pixel is seen the same in both: of one that hardly is, its colour hardly counts. */
  const alike = (now, then, at) => {
    const [a, b] = [now[at + 3], then[at + 3]];
    if (Math.abs(a - b) > SAME) return false;
    return [0, 1, 2].every((channel) => Math.abs(now[at + channel] * a - then[at + channel] * b) <= SAME * 255);
  };

  return (now) => {
    const third = index++ % 3 === 2;
    const box = all ? (left ?? [width, height, 0, 0]) : [0, 0, width, height];
    if (!all) {
      all = Buffer.from(now);
      without = Buffer.from(now);
    }
    for (let y = 0; y < height; y++) {
      for (let x = 0; x < width; x++) {
        const at = (y * width + x) * 4;
        if (alike(now, all, at) && (third || alike(now, without, at))) continue;
        box[0] = Math.min(box[0], x);
        box[1] = Math.min(box[1], y);
        box[2] = Math.max(box[2], x + 1);
        box[3] = Math.max(box[3], y + 1);
      }
    }
    // With nothing to paint a frame still needs a box, and a WebP places each at an even pixel.
    if (box[2] <= box[0]) box.splice(0, 4, 0, 0, 2, 2);
    const [x, y] = [box[0] - (box[0] % 2), box[1] - (box[1] % 2)];
    const [w, h] = [box[2] - x, box[3] - y];
    const pixels = Buffer.alloc(w * h * 4);
    for (let line = 0; line < h; line++) {
      const start = ((y + line) * width + x) * 4;
      const end = start + w * 4;
      now.copy(pixels, line * w * 4, start, end);
      now.copy(all, start, start, end);
      if (!third) now.copy(without, start, start, end);
    }
    left = third ? [x, y, x + w, y + h] : null;
    return { x, y, width: w, height: h, pixels, opaque: true };
  };
}

/** How solid is the part of an evened picture that moves, of 255, and in how large steps the rest goes. */
const EVEN = 240;
const STEP = 32;

/**
 * Makes the part that moves of a picture all as solid, in every one of its `frames`, and the rest as it is
 * at most, in steps. How solid each pixel is takes most of the weight of something that lets see behind it:
 * so it is the same in all of them, and simple. The colours are mixed with `behind`, more or less what is
 * there, so that over it nothing looks different.
 */
export function evened(frames, width, behind) {
  const count = frames[0].length / 4;
  const height = count / width;
  const under = [1, 3, 5].map((at) => parseInt(behind.slice(at, at + 2), 16));
  const clear = new Uint8Array(count);
  let moves = new Uint8Array(count);
  for (const frame of frames) {
    for (let pixel = 0; pixel < count; pixel++) {
      const at = pixel * 4;
      clear[pixel] = Math.max(clear[pixel], frame[at + 3]);
      if (moves[pixel]) continue;
      const seen = (of, channel) => of[at + channel] * of[at + 3];
      if (Math.abs(frame[at + 3] - frames[0][at + 3]) > SAME || [0, 1, 2].some((channel) => Math.abs(seen(frame, channel) - seen(frames[0], channel)) > SAME * 255)) moves[pixel] = 1;
    }
  }
  // Its holes are closed: it grows, and then it shrinks.
  for (const value of [1, 1, 1, 1, 1, 0, 0, 0, 0]) {
    const next = Uint8Array.from(moves);
    for (let y = 1; y < height - 1; y++) {
      for (let x = 1; x < width - 1; x++) {
        const at = y * width + x;
        if ([at - 1, at + 1, at - width, at + width].some((beside) => moves[beside] === value)) next[at] = value;
      }
    }
    moves = next;
  }
  return frames.map((frame) => {
    const even = Buffer.alloc(frame.length);
    for (let pixel = 0; pixel < count; pixel++) {
      const at = pixel * 4;
      const as = moves[pixel] ? EVEN : Math.min(255, Math.ceil(clear[pixel] / STEP) * STEP);
      const own = Math.min(frame[at + 3], as);
      for (let channel = 0; channel < 3; channel++) {
        even[at + channel] = as === 0 ? under[channel] : Math.round((own * frame[at + channel] + (as - own) * under[channel]) / as);
      }
      even[at + 3] = as;
    }
    return even;
  });
}

/** The size an SVG says it has. */
const sizeOf = (svg) => /width="(\d+)" height="(\d+)"/.exec(svg).slice(1).map(Number);

/**
 * Puts `svg` in `page` and gives what takes it at a millisecond of its loop, as a PNG. Where it paints
 * nothing it is white, as a page is, unless `isClear`: then it is transparent.
 */
async function shown(page, svg, isClear) {
  const [width, height] = sizeOf(svg);
  await page.setViewportSize({ width, height });
  await page.setContent(`<body style="margin:0">${svg}</body>`);
  // A line with this keeps the width it had when it was laid out, however it has turned since: it is laid out again.
  const again = svg.includes("non-scaling-stroke");
  return async (ms) => {
    await page.evaluate(
      ({ time, again }) => {
        if (again) {
          const drawing = document.querySelector("svg");
          drawing.style.display = "none";
          drawing.getBoundingClientRect();
          drawing.style.display = "";
        }
        for (const animation of document.getAnimations()) {
          animation.pause();
          animation.currentTime = time;
        }
      },
      { time: ms, again },
    );
    // With the computer busy the picture could be taken before the browser paints that moment.
    await page.evaluate(() => new Promise((painted) => requestAnimationFrame(() => requestAnimationFrame(painted))));
    return page.screenshot({ omitBackground: isClear });
  };
}

/** What `make` does with a folder of its own, which is gone afterwards. */
async function withFrames(make) {
  const scratch = join(ROOT, ".scratch");
  mkdirSync(scratch, { recursive: true });
  const frames = mkdtempSync(join(scratch, "frames-"));
  try {
    await make(frames);
  } finally {
    rmSync(frames, { recursive: true, force: true });
  }
}

/** Writes `svg` in `file`, as it is at the second `start` of its loop. One that lets see what is behind it is `isClear`. */
export async function renderStill(page, svg, file, { start = 0, quality = STILL_QUALITY, isClear = false } = {}) {
  const at = await shown(page, svg, isClear);
  await withFrames(async (frames) => {
    const png = join(frames, "still.png");
    writeFileSync(png, await at(start * 1000));
    run("cwebp", ["-quiet", "-q", `${quality}`, "-o", file, "--", png]);
  });
}

/**
 * Writes the `loop` seconds of `svg` in `file`, from the second `start`, which is all that is seen with
 * Reduce motion. With `everySecond` it has a frame for each second, for what changes all at once. One
 * that lets see what is behind it is `isClear`; if a good part of it moves, `behind` is more or less the
 * colour of what is there ([`evened`]).
 */
export async function renderMoving(page, svg, file, { loop, start = 0, quality = MOVING_QUALITY, everySecond = false, isClear = false, behind }) {
  const at = await shown(page, svg, isClear);
  const from = start * 1000;
  await withFrames(async (frames) => {
    if (everySecond) {
      const pngs = [];
      for (let second = 0; second < loop; second++) {
        pngs.push(join(frames, `${second}.png`));
        writeFileSync(pngs.at(-1), await at(from + second * 1000));
      }
      run("img2webp", ["-loop", "0", "-lossy", "-q", `${quality}`, "-m", "4", "-d", `${SECOND_MS}`, ...pngs, "-o", file]);
      return;
    }
    const [width, height] = sizeOf(svg);
    const paint = (isClear ? clearPainter : painter)(width, height);
    const parts = [];
    const frameAt = async (index) => pixelsOf(page, await at(from + (index * 1000) / FRAMES_A_SECOND));
    let even;
    if (behind !== undefined) {
      const all = [];
      for (let index = 0; index < loop * FRAMES_A_SECOND; index++) all.push(await frameAt(index));
      even = evened(all, width, behind);
    }
    for (let index = 0; index < loop * FRAMES_A_SECOND; index++) {
      const painted = paint(even?.[index] ?? (await frameAt(index)));
      const part = join(frames, `${index}.webp`);
      const drawn = join(frames, "frame.pam");
      writeFileSync(drawn, pam(painted.width, painted.height, painted.pixels));
      run("cwebp", ["-quiet", "-q", `${quality}`, "-m", "4", "-alpha_q", "100", "-exact", "-o", part, "--", drawn]);
      // Its place, that it stays there for the next one, and whether what was under it is seen.
      parts.push("-frame", part, `+${FRAME_MS}+${painted.x}+${painted.y}+0${painted.opaque ? "-b" : "+b"}`);
    }
    run("webpmux", [...parts, "-loop", "0", "-o", file]);
  });
}

/**
 * What the `render.mjs` of a template does with its arguments, `[--write] [name…]`: draws the pictures
 * named, or all of them, in `.scratch/<scratch>/`, or with `--write` in the template. `loops` has the
 * seconds of the ones that move, `starts` where the loop of one begins, `everySecond` the ones that
 * change once a second, `clear` the ones that let see what is behind them, `behind` the colour of that for
 * the ones that move all over, `qualities` that of the ones with another, from 0 to 100, and `folderOf` the folder of
 * `template` each is in.
 */
export async function renderAll(args, { pictures, loops = {}, starts = {}, everySecond = [], clear = [], behind = {}, qualities = {}, folderOf = () => "images", template, scratch }) {
  const named = args.filter((arg) => arg !== "--write");
  const unknown = named.filter((name) => !Object.hasOwn(pictures, name));
  if (unknown.length > 0) {
    throw new Error(`No picture is called ${unknown.join(", ")}. There are: ${Object.keys(pictures).join(", ")}`);
  }
  const missing = TOOLS.filter((tool) => spawnSync(tool, ["-version"]).error);
  if (missing.length > 0) {
    throw new Error(`Not on the PATH: ${missing.join(", ")}. They come with libwebp: https://developers.google.com/speed/webp/download`);
  }
  const browser = await chromium.launch();
  try {
    for (const name of named.length > 0 ? named : Object.keys(pictures)) {
      const folder = args.includes("--write") ? join(ROOT, template, folderOf(name)) : join(ROOT, ".scratch", scratch);
      mkdirSync(folder, { recursive: true });
      const file = join(folder, `${name}.webp`);
      const page = await browser.newPage();
      const start = starts[name] ?? 0;
      if (Object.hasOwn(loops, name)) {
        await renderMoving(page, pictures[name], file, { loop: loops[name], start, everySecond: everySecond.includes(name), isClear: clear.includes(name), behind: behind[name], quality: qualities[name] });
      } else {
        await renderStill(page, pictures[name], file, { start, isClear: clear.includes(name) });
      }
      await page.close();
      console.log(`${file}: ${sizeOf(pictures[name]).join(" × ")}, ${statSync(file).size} bytes`);
    }
  } finally {
    await browser.close();
  }
}
