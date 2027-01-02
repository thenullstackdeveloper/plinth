// @vitest-environment node
import { inflateSync } from "node:zlib";

import { expect, it } from "vitest";

import { palettePng } from "./palette-png.mjs";

/** The chunks of `png`, by their name. */
function chunksOf(png) {
  const chunks = {};
  for (let at = 8; at < png.length; at += png.readUInt32BE(at) + 12) {
    chunks[png.toString("latin1", at + 4, at + 8)] = png.subarray(at + 8, at + 8 + png.readUInt32BE(at));
  }
  return chunks;
}

/** What is painted in each pixel of `png`, as RGB. */
function paintedIn(png) {
  const { IHDR, PLTE, IDAT } = chunksOf(png);
  const [width, height] = [IHDR.readUInt32BE(0), IHDR.readUInt32BE(4)];
  const rows = inflateSync(IDAT);
  return Array.from({ length: width * height }, (_, at) => {
    const index = rows[Math.floor(at / width) * (width + 1) + 1 + (at % width)];
    return [...PLTE.subarray(index * 3, index * 3 + 3)];
  });
}

const rgba = (colours) => Buffer.from(colours.flatMap((rgb) => [...rgb, 255]));

it("a picture with few colours has them all as they were", () => {
  const colours = [[255, 0, 0], [18, 18, 26], [255, 255, 255], [18, 18, 26], [224, 173, 80], [0, 0, 0]];
  const png = palettePng(3, 2, rgba(colours));
  expect(png.subarray(0, 8)).toEqual(Buffer.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]));
  expect(chunksOf(png).PLTE).toHaveLength(5 * 3);
  expect(paintedIn(png)).toEqual(colours);
});

it("one with more than there can be has those nearest to them", () => {
  const colours = Array.from({ length: 64 * 64 }, (_, at) => [(at % 64) * 4, Math.floor(at / 64) * 4, 128]);
  const png = palettePng(64, 64, rgba(colours));
  expect(chunksOf(png).PLTE.length).toBeLessThanOrEqual(256 * 3);
  const apart = paintedIn(png).map((rgb, at) => Math.max(...rgb.map((one, channel) => Math.abs(one - colours[at][channel]))));
  expect(Math.max(...apart)).toBeLessThan(24);
});
