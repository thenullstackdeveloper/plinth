// Draws `theme-cristal-motion/bokeh.webp`, the moving background of the reference template of
// `cristal` in motion, from the still `theme-cristal/bokeh.svg`: each light goes once round a
// small ellipse about its place. By default it writes to `.scratch/bokeh.webp`; `--write` writes
// the reference template's own, and `crates/plinth-infra/tests/moving_background.rs` checks it.
//
//   node ui/scripts/moving-bokeh.mjs [--write]
//
// It draws with the Chromium of Playwright, so another version may give other bytes. Then the
// fixture of the reference template is written again:
//
//   PLINTH_UPDATE_FIXTURES=1 cargo test -p plinth-tauri --test generated

import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

import { chromium } from "@playwright/test";

const ROOT = join(dirname(fileURLToPath(import.meta.url)), "../..");
const REFERENCE = join(ROOT, "crates/plinth-tauri/tests/reference");

const WIDTH = 1024;
const HEIGHT = 256;
/** 120 frames of 67 ms: a turn of 8.04 seconds at 15 frames a second. */
const FRAMES = 120;
const FRAME_MS = 67;
const QUALITY = 0.8;
/** Lights that cross add up: a little dimmer, they shine no more than the still ones. */
const DIMMED = 0.85;
/** The golden angle, as a part of a turn: it spreads the phases of the lights with no pattern. */
const PHASE = 0.381966;

/** The picture at frame `k`: each light of `svg` moved along its ellipse and dimmed. */
function frameOf(svg, k) {
  let light = 0;
  return svg.replace(/<circle cx="(\d+)" cy="(\d+)"([^>]*?) opacity="([\d.]+)"/g, (_tag, cx, cy, rest, opacity) => {
    const angle = 2 * Math.PI * (k / FRAMES + ((light * PHASE) % 1));
    const reach = 24 + 8 * (light % 4);
    light += 1;
    const x = (Number(cx) + Math.cos(angle) * reach).toFixed(2);
    const y = (Number(cy) + (Math.sin(angle) * reach) / 2).toFixed(2);
    return `<circle cx="${x}" cy="${y}"${rest} opacity="${(Number(opacity) * DIMMED).toFixed(3)}"`;
  });
}

/** Each of `svgs` drawn by Chromium and encoded as a WebP, in base64. */
async function drawn(svgs) {
  const browser = await chromium.launch();
  try {
    const page = await browser.newPage();
    return await page.evaluate(
      async ([uris, width, height, quality]) => {
        const canvas = document.createElement("canvas");
        canvas.width = width;
        canvas.height = height;
        const context = canvas.getContext("2d", { alpha: false });
        const frames = [];
        for (const uri of uris) {
          const image = new Image();
          image.src = uri;
          await image.decode();
          context.drawImage(image, 0, 0, width, height);
          frames.push(canvas.toDataURL("image/webp", quality).split(",")[1]);
        }
        return frames;
      },
      [svgs.map((svg) => `data:image/svg+xml;base64,${Buffer.from(svg).toString("base64")}`), WIDTH, HEIGHT, QUALITY],
    );
  } finally {
    await browser.close();
  }
}

/** A number in three bytes, the lowest first. */
const u24 = (value) => Buffer.from([value & 255, (value >> 8) & 255, (value >> 16) & 255]);

/** A RIFF chunk: its name, its size and its bytes, padded to an even length. */
function chunk(name, data) {
  const head = Buffer.alloc(8);
  head.write(name, 0, "latin1");
  head.writeUInt32LE(data.length, 4);
  return Buffer.concat([head, data, Buffer.alloc(data.length % 2)]);
}

/** The `VP8 ` chunk of a WebP of one opaque picture, with its head. */
function picture(webp) {
  for (let at = 12; at + 8 <= webp.length; ) {
    const size = webp.readUInt32LE(at + 4);
    const end = at + 8 + size + (size % 2);
    if (webp.toString("latin1", at, at + 4) === "VP8 ") return webp.subarray(at, end);
    at = end;
  }
  throw new Error("Chromium gave no lossy WebP");
}

/** An animated WebP of `frames`, each over the whole picture, for ever. */
function animated(frames) {
  const size = Buffer.concat([u24(WIDTH - 1), u24(HEIGHT - 1)]);
  const body = Buffer.concat([
    Buffer.from("WEBP"),
    // Flags: animated.
    chunk("VP8X", Buffer.concat([Buffer.from([2, 0, 0, 0]), size])),
    // An opaque black ground, and 0 turns: without end.
    chunk("ANIM", Buffer.from([0, 0, 0, 255, 0, 0])),
    // Each at the corner, not blended with the one before.
    ...frames.map((frame) =>
      chunk("ANMF", Buffer.concat([u24(0), u24(0), size, u24(FRAME_MS), Buffer.from([2]), picture(frame)])),
    ),
  ]);
  return chunk("RIFF", body);
}

const still = readFileSync(join(REFERENCE, "theme-cristal/bokeh.svg"), "utf8");
const frames = await drawn(Array.from({ length: FRAMES }, (_, k) => frameOf(still, k)));
const webp = animated(frames.map((frame) => Buffer.from(frame, "base64")));
const file = process.argv.includes("--write")
  ? join(REFERENCE, "theme-cristal-motion/bokeh.webp")
  : join(ROOT, ".scratch/bokeh.webp");
mkdirSync(dirname(file), { recursive: true });
writeFileSync(file, webp);
console.log(`${file}: ${FRAMES} frames, ${webp.length} bytes`);
