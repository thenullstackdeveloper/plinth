// Writes a picture as a PNG of 256 colours at most, which takes a third of what one with all of them does, or less: for the
// windows of the docs, which are flat but for the pictures of a template. It needs nothing but Node.
import { deflateSync } from "node:zlib";

const MOST = 256;
/** How many times each colour goes to the middle of those nearest to it. */
const TURNS = 25;
/** How much of what a pixel lacks of its colour goes to those beside it, so a soft shade shows no steps. With all of it, it weighs half as much again. */
const SPREAD = 0.2;

/** The colours of `pixels`, each close to others with one of `bits` bits a channel: their sum and how many there are. */
function colours(pixels, bits) {
  const shift = 8 - bits;
  const found = new Map();
  for (let at = 0; at < pixels.length; at += 4) {
    const key = ((pixels[at] >> shift) << (2 * bits)) | ((pixels[at + 1] >> shift) << bits) | (pixels[at + 2] >> shift);
    const one = found.get(key) ?? { count: 0, sum: [0, 0, 0] };
    one.count += 1;
    for (let channel = 0; channel < 3; channel++) one.sum[channel] += pixels[at + channel];
    found.set(key, one);
  }
  // One that is in many places counts for more, but not so much that a small thing has no colour of its own.
  return [...found.values()].map(({ count, sum }) => ({ weight: Math.sqrt(count), rgb: sum.map((all) => all / count) }));
}

const apart = (a, b) => (a[0] - b[0]) ** 2 + (a[1] - b[1]) ** 2 + (a[2] - b[2]) ** 2;

function meanOf(all) {
  const weight = all.reduce((sum, one) => sum + one.weight, 0);
  return [0, 1, 2].map((channel) => all.reduce((sum, one) => sum + one.rgb[channel] * one.weight, 0) / weight);
}

function nearest(palette, rgb) {
  let [best, least] = [0, Infinity];
  for (let index = 0; index < palette.length; index++) {
    const distance = apart(palette[index], rgb);
    if (distance < least) [best, least] = [index, distance];
  }
  return best;
}

/** `count` colours at most that stand for `all`: the group that varies most is halved until there are as many, and then each goes to the middle of what is nearest to it. */
function paletteOf(all, count) {
  const groupOf = (members) => {
    const mean = meanOf(members);
    const spread = [0, 1, 2].map((channel) => members.reduce((sum, one) => sum + one.weight * (one.rgb[channel] - mean[channel]) ** 2, 0));
    const channel = spread.indexOf(Math.max(...spread));
    return { members, mean, channel, error: spread[channel] };
  };
  const groups = [groupOf(all)];
  while (groups.length < count) {
    const worst = groups.reduce((a, b) => (b.error > a.error ? b : a));
    // Every group has a colour of its own: what is left is of the sums.
    if (worst.error < 0.01) break;
    const { members, mean, channel } = worst;
    const isUnder = (one) => one.rgb[channel] <= mean[channel];
    groups.splice(groups.indexOf(worst), 1, groupOf(members.filter(isUnder)), groupOf(members.filter((one) => !isUnder(one))));
  }
  let palette = groups.map(({ mean }) => mean);
  for (let turn = 0; turn < TURNS; turn++) {
    const near = palette.map(() => []);
    for (const one of all) near[nearest(palette, one.rgb)].push(one);
    palette = near.map((members, index) => (members.length > 0 ? meanOf(members) : palette[index]));
  }
  return palette.map((rgb) => rgb.map(Math.round));
}

const CRC = Uint32Array.from({ length: 256 }, (_, n) => {
  for (let bit = 0; bit < 8; bit++) n = n & 1 ? 0xedb88320 ^ (n >>> 1) : n >>> 1;
  return n;
});

function chunk(name, data) {
  const body = Buffer.concat([Buffer.from(name, "latin1"), data]);
  const crc = body.reduce((sum, byte) => CRC[(sum ^ byte) & 0xff] ^ (sum >>> 8), 0xffffffff) ^ 0xffffffff;
  const whole = Buffer.alloc(body.length + 8);
  whole.writeUInt32BE(data.length, 0);
  body.copy(whole, 4);
  whole.writeUInt32BE(crc >>> 0, body.length + 4);
  return whole;
}

/** The PNG of `width` by `height` of `pixels`, which are RGBA and have nothing transparent, with `most` colours at most. */
export function palettePng(width, height, pixels, most = MOST) {
  const palette = paletteOf(colours(pixels, 6), most);
  const rows = Buffer.alloc((width + 1) * height);
  const known = new Map();
  /** What is still owed to the pixels of this row and of the next, a channel after another. */
  let [owed, next] = [new Float32Array((width + 2) * 3), new Float32Array((width + 2) * 3)];
  for (let y = 0; y < height; y++) {
    for (let x = 0; x < width; x++) {
      const at = (y * width + x) * 4;
      const wanted = [0, 1, 2].map((channel) => Math.max(0, Math.min(255, Math.round(pixels[at + channel] + owed[(x + 1) * 3 + channel]))));
      const key = (wanted[0] << 16) | (wanted[1] << 8) | wanted[2];
      let index = known.get(key);
      if (index === undefined) known.set(key, (index = nearest(palette, wanted)));
      rows[y * (width + 1) + 1 + x] = index;
      for (let channel = 0; channel < 3; channel++) {
        const error = (wanted[channel] - palette[index][channel]) * SPREAD;
        owed[(x + 2) * 3 + channel] += (error * 7) / 16;
        next[x * 3 + channel] += (error * 3) / 16;
        next[(x + 1) * 3 + channel] += (error * 5) / 16;
        next[(x + 2) * 3 + channel] += error / 16;
      }
    }
    [owed, next] = [next, owed.fill(0)];
  }
  const header = Buffer.alloc(13);
  header.writeUInt32BE(width, 0);
  header.writeUInt32BE(height, 4);
  // Eight bits each, of a palette.
  header.set([8, 3, 0, 0, 0], 8);
  return Buffer.concat([
    Buffer.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]),
    chunk("IHDR", header),
    chunk("PLTE", Buffer.from(palette.flat())),
    chunk("IDAT", deflateSync(rows, { level: 9, memLevel: 9 })),
    chunk("IEND", Buffer.alloc(0)),
  ]);
}
