// @vitest-environment node
import { spawnSync } from "node:child_process";
import { mkdtempSync, readFileSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { chromium } from "@playwright/test";
import { afterAll, beforeAll, describe, expect, it } from "vitest";

import { painter, renderMoving, renderStill } from "./encode.mjs";

/** The tools of libwebp, which only who draws the pictures again needs: without them there is nothing to look at here. */
const hasTools = ["cwebp", "webpmux", "img2webp"].every((tool) => spawnSync(tool, ["-version"]).error === undefined);

const [WIDTH, HEIGHT] = [64, 48];

/** A dark picture with a light square for each of `squares`, `[x, y, width, height, from]`, which is there from its part `from` of the `loop`, in seconds, on. In multiples of 8: a box may be a little larger than what changes, to begin and end in one. */
const picture = (loop, squares) => {
  const css = squares.map(([, , , , from], at) => `.s${at}{animation:s${at} ${loop}s steps(1) infinite}@keyframes s${at}{0%{opacity:0}${from}%{opacity:1}}`).join("");
  const drawn = squares.map(([x, y, width, height], at) => `<rect class="s${at}" x="${x}" y="${y}" width="${width}" height="${height}" fill="#ffffff"/>`).join("");
  return `<svg xmlns="http://www.w3.org/2000/svg" width="${WIDTH}" height="${HEIGHT}" viewBox="0 0 ${WIDTH} ${HEIGHT}"><style>${css}</style><rect width="${WIDTH}" height="${HEIGHT}" fill="#102030"/>${drawn}</svg>`;
};

/** The chunks of the WebP `bytes`, in order: the name of each and what it has. */
function chunksOf(bytes) {
  expect([bytes.toString("latin1", 0, 4), bytes.toString("latin1", 8, 12)]).toEqual(["RIFF", "WEBP"]);
  const chunks = [];
  for (let at = 12; at < bytes.length; ) {
    const size = bytes.readUInt32LE(at + 4);
    chunks.push([bytes.toString("latin1", at, at + 4), bytes.subarray(at + 8, at + 8 + size)]);
    at += 8 + size + (size % 2);
  }
  return chunks;
}

/** Each frame of the WebP `bytes`: the box it repaints, `[x, y, width, height]`, how long it lasts, in milliseconds, and whether what was there is gone under it. */
const framesOf = (bytes) =>
  chunksOf(bytes)
    .filter(([name]) => name === "ANMF")
    .map(([, frame]) => ({
      box: [2 * frame.readUIntLE(0, 3), 2 * frame.readUIntLE(3, 3), frame.readUIntLE(6, 3) + 1, frame.readUIntLE(9, 3) + 1],
      ms: frame.readUIntLE(12, 3),
      covers: (frame[15] & 0b10) !== 0,
    }));

const WHOLE = [0, 0, WIDTH, HEIGHT];

describe.skipIf(!hasTools)("a drawing saved as a WebP", { timeout: 60_000 }, () => {
  let folder;
  let browser;
  let page;
  beforeAll(async () => {
    folder = mkdtempSync(join(tmpdir(), "plinth-encode-"));
    browser = await chromium.launch();
    page = await browser.newPage({ viewport: { width: WIDTH, height: HEIGHT } });
  }, 60_000);
  afterAll(async () => {
    await browser?.close();
    if (folder) rmSync(folder, { recursive: true, force: true });
  });

  /** The bytes `render` writes. */
  const saved = async (render) => {
    const file = join(folder, "picture.webp");
    await render(file);
    return readFileSync(file);
  };

  it("has in each frame only the box of what changes", async () => {
    const svg = picture(0.2, [[16, 8, 16, 8, 25], [40, 32, 8, 8, 60]]);
    const frames = framesOf(await saved((file) => renderMoving(page, svg, file, { loop: 0.2, quality: 60 })));
    expect(frames.map(({ box }) => box)).toEqual([WHOLE, [16, 8, 16, 8], [40, 32, 8, 8]]);
    // Fifteen a second.
    for (const { ms } of frames) expect(Math.abs(ms - 1000 / 15)).toBeLessThanOrEqual(1);
  });

  // So that the panel can leave out every third one.
  it("repaints after every third frame what that one touched too", async () => {
    const svg = picture(0.4, [[0, 0, 8, 8, 10], [40, 32, 8, 8, 25], [16, 8, 16, 8, 42], [56, 0, 8, 8, 60], [0, 40, 8, 8, 75]]);
    const frames = framesOf(await saved((file) => renderMoving(page, svg, file, { loop: 0.4, quality: 60 })));
    expect(frames.map(({ box }) => box)).toEqual([WHOLE, [0, 0, 8, 8], [40, 32, 8, 8], [16, 8, 32, 32], [56, 0, 8, 8], [0, 40, 8, 8]]);
    // All of it: without the third, what is left there is older.
    expect(frames.map(({ covers }) => covers)).toEqual([true, false, false, true, false, false]);
  });

  it("has a frame a second when it only changes then", async () => {
    const svg = picture(2, [[16, 8, 16, 8, 50]]);
    const frames = framesOf(await saved((file) => renderMoving(page, svg, file, { loop: 2, quality: 60, everySecond: true })));
    expect(frames).toHaveLength(2);
    for (const { ms } of frames) expect(Math.abs(ms - 1000)).toBeLessThanOrEqual(10);
  });

  it("is a single picture of its size when it is still", async () => {
    const bytes = await saved((file) => renderStill(page, picture(1, []), file, 80));
    const chunks = Object.fromEntries(chunksOf(bytes));
    expect(Object.keys(chunks)).not.toContain("ANMF");
    // The size of a picture of the lossy kind is after its signature, of 6 bytes.
    expect([chunks["VP8 "].readUInt16LE(6), chunks["VP8 "].readUInt16LE(8)]).toEqual([WIDTH, HEIGHT]);
  });

  it("lets see what is behind it only when it is asked to", async () => {
    const half = `<svg xmlns="http://www.w3.org/2000/svg" width="${WIDTH}" height="${HEIGHT}"><rect width="32" height="${HEIGHT}" fill="#102030"/></svg>`;
    const names = async (options) => chunksOf(await saved((file) => renderStill(page, half, file, options))).map(([name]) => name);
    expect(await names({ isClear: true })).toContain("ALPH");
    expect(await names({})).not.toContain("ALPH");
  });
});

// Without a tool nor a browser: what it gives is pixels.
describe("what each frame paints", () => {
  /** A dark picture of 32 by 16 with the blocks `lit`, by their column and their row, of white. */
  const frame = (lit) => {
    const pixels = Buffer.alloc(32 * 16 * 4, Buffer.from([16, 32, 48, 255]));
    for (const [column, row] of lit) {
      for (let y = row * 8; y < row * 8 + 8; y++) pixels.fill(255, (y * 32 + column * 8) * 4, (y * 32 + column * 8 + 8) * 4);
    }
    return pixels;
  };
  /** The colour and the opacity of a pixel of what a frame painted, in its box. */
  const at = ({ pixels, width }, x, y) => [...pixels.subarray((y * width + x) * 4, (y * width + x) * 4 + 4)];

  it("is the whole picture, then only what changes, and after a third all that it touched", () => {
    const paint = painter(32, 16);
    const [whole, second, third, fourth] = [[], [[0, 0]], [[0, 0], [3, 1]], [[0, 0], [1, 0], [3, 1]]].map((lit) => paint(frame(lit)));
    const boxOf = ({ x, y, width, height, opaque }) => [x, y, width, height, opaque];
    expect([whole, second, third, fourth].map(boxOf)).toEqual([
      [0, 0, 32, 16, true],
      [0, 0, 8, 8, false],
      [24, 8, 8, 8, false],
      [8, 0, 24, 16, true],
    ]);
    // In that box nothing is left to what was there: neither what did not change nor what the third did.
    for (let y = 0; y < 16; y++) for (let x = 0; x < 24; x++) expect(at(fourth, x, y)[3]).toBe(255);
    expect(at(fourth, 0, 0)).toEqual([255, 255, 255, 255]);
    expect(at(fourth, 16, 8)).toEqual([255, 255, 255, 255]);
    expect(at(fourth, 8, 0)).toEqual([16, 32, 48, 255]);
  });
});
