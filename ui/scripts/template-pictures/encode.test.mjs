// @vitest-environment node
import { spawnSync } from "node:child_process";
import { mkdtempSync, readFileSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { chromium } from "@playwright/test";
import { afterAll, beforeAll, describe, expect, it } from "vitest";

import { clearPainter, evened, painter, renderMoving, renderStill } from "./encode.mjs";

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

  // The browser keeps the width such a line had before it turned: it would be as thick as it was.
  it("draws a line that does not scale as it is at its time", async () => {
    const turned = (css) =>
      `<svg xmlns="http://www.w3.org/2000/svg" width="${WIDTH}" height="${HEIGHT}"><style>${css}</style><rect width="${WIDTH}" height="${HEIGHT}" fill="#102030"/><g transform="translate(32 24) scale(1 .2)"><g class="a"><path d="M-20 0H20" stroke="#ffffff" stroke-width="8" vector-effect="non-scaling-stroke"/></g></g></svg>`;
    const turning = turned(".a{animation:a .2s linear infinite}@keyframes a{to{transform:rotate(180deg)}}");
    const drawn = await saved((file) => renderStill(page, turning, file, { start: 0.1 }));
    expect(drawn.equals(await saved((file) => renderStill(page, turned(".a{transform:rotate(90deg)}"), file)))).toBe(true);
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

  // Painted over what is there, what lets see behind it would rub nothing out.
  it("takes the place of its box in each frame when it lets see what is behind it", async () => {
    const css = ".a{animation:a .2s steps(1) infinite}@keyframes a{0%{transform:none}25%{transform:translateX(16px)}60%{transform:translateX(32px)}}";
    const svg = `<svg xmlns="http://www.w3.org/2000/svg" width="${WIDTH}" height="${HEIGHT}"><style>${css}</style><rect class="a" x="8" y="8" width="8" height="8" fill="#ffffff"/></svg>`;
    const bytes = await saved((file) => renderMoving(page, svg, file, { loop: 0.2, quality: 60, isClear: true }));
    expect(chunksOf(bytes).filter(([name, data]) => name === "ANMF" && data.toString("latin1", 16, 20) !== "ALPH")).toEqual([]);
    const frames = framesOf(bytes);
    expect(frames.map(({ box }) => box)).toEqual([WHOLE, [8, 8, 24, 8], [24, 8, 24, 8]]);
    expect(frames.map(({ covers }) => covers)).toEqual([true, true, true]);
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

  /** A clear picture of 32 by 16 with the blocks `lit`, by their column and their row, of white. */
  const clear = (lit) => {
    const pixels = Buffer.alloc(32 * 16 * 4);
    for (const [column, row] of lit) {
      for (let y = row * 8; y < row * 8 + 8; y++) pixels.fill(255, (y * 32 + column * 8) * 4, (y * 32 + column * 8 + 8) * 4);
    }
    return pixels;
  };
  /** What is seen after each of `frames`, painted one in place of another, without the ones of `skipped`. */
  const seen = (frames, skipped = () => false) => {
    const paint = clearPainter(32, 16);
    const canvas = Buffer.alloc(32 * 16 * 4);
    return frames.map((pixels, index) => {
      const box = paint(pixels);
      if (skipped(index)) return null;
      for (let line = 0; line < box.height; line++) box.pixels.copy(canvas, ((box.y + line) * 32 + box.x) * 4, line * box.width * 4, (line + 1) * box.width * 4);
      return Buffer.from(canvas);
    });
  };
  const WALK = [[[0, 0]], [[1, 0]], [[2, 1]], [[3, 0]], [[3, 1]], [[0, 1]], [[1, 1]], []].map(clear);

  it("leaves nothing of the frame before when it lets see what is behind it", () => {
    seen(WALK).forEach((canvas, index) => expect(canvas.equals(WALK[index]), `the frame ${index}`).toBe(true));
  });

  it("lets its thirds be left out when it lets see what is behind it", () => {
    seen(WALK, (index) => index % 3 === 2).forEach((canvas, index) => {
      if (canvas) expect(canvas.equals(WALK[index]), `the frame ${index}`).toBe(true);
    });
  });

  // The program leaves a third out only if the next one is over all its box.
  it("is over all the box of the third before it, even where hardly anything changes", () => {
    const paint = clearPainter(32, 16);
    const grey = (level) => {
      const pixels = clear([[0, 0]]);
      for (let y = 8; y < 16; y++) pixels.fill(Buffer.from([level, level, level, 255]), (y * 32 + 24) * 4, (y * 32 + 32) * 4);
      return pixels;
    };
    // The fourth is halfway: near enough what the third left and what there was before.
    const boxes = [100, 100, 110, 105].map((level) => paint(grey(level))).map(({ x, y, width, height }) => [x, y, width, height]);
    expect(boxes[2]).toEqual([24, 8, 8, 8]);
    expect(boxes[3]).toEqual([24, 8, 8, 8]);
  });

  it("paints only its box when it lets see what is behind it, at an even pixel", () => {
    const paint = clearPainter(32, 16);
    const odd = Buffer.from(clear([]));
    odd.fill(255, (5 * 32 + 9) * 4, (5 * 32 + 10) * 4);
    const boxes = [clear([]), odd, odd].map(paint).map(({ x, y, width, height, opaque }) => [x, y, width, height, opaque]);
    expect(boxes).toEqual([[0, 0, 32, 16, true], [8, 4, 2, 2, true], [0, 0, 2, 2, true]]);
  });

  describe("evened", () => {
    const SIDE = 24;
    /** A picture of 24 by 24 with a glass half clear on its left and, on its right, a block that is there or not. */
    const glass = (isThere) => {
      const pixels = Buffer.alloc(SIDE * SIDE * 4);
      for (let y = 4; y < 20; y++) {
        pixels.fill(Buffer.from([200, 100, 0, 100]), (y * SIDE + 1) * 4, (y * SIDE + 4) * 4);
        if (isThere) pixels.fill(Buffer.from([255, 255, 255, 255]), (y * SIDE + 12) * 4, (y * SIDE + 20) * 4);
      }
      return pixels;
    };
    const pixel = (frame, x, y) => [...frame.subarray((y * SIDE + x) * 4, (y * SIDE + x) * 4 + 4)];
    const even = evened([glass(false), glass(true)], SIDE, "#102030");

    it("is as solid in every frame, the same all over what moves", () => {
      const solid = (frame) => frame.filter((_, at) => at % 4 === 3);
      expect(solid(even[0]).equals(solid(even[1]))).toBe(true);
      expect(new Set([13, 15, 18].flatMap((x) => [6, 12, 18].map((y) => pixel(even[0], x, y)[3])))).toEqual(new Set([240]));
    });

    it("has the colour of what is behind it where there is nothing, and lets it all be seen far from what moves", () => {
      expect(pixel(even[0], 15, 12)).toEqual([16, 32, 48, 240]);
      expect(pixel(even[1], 15, 12)).toEqual([255, 255, 255, 240]);
      expect(pixel(even[0], 0, 0)[3]).toBe(0);
    });

    it("looks the same over what is behind it where it does not move", () => {
      const over = ([r, g, b, a]) => [r, g, b].map((value, at) => Math.round((value * a + [16, 32, 48][at] * (255 - a)) / 255));
      const [was, is] = [over([200, 100, 0, 100]), over(pixel(even[0], 2, 12))];
      was.forEach((value, at) => expect(Math.abs(value - is[at])).toBeLessThanOrEqual(1));
    });
  });
});
