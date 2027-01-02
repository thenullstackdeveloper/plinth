import { expect, type Page } from "@playwright/test";

/** What the tests ask of a picture that moves, by its drawing: an SVG whose animations are stopped at each time. */

/** Each length of the animations of `svg`, in milliseconds. */
export async function loopsOf(page: Page, svg: string): Promise<number[]> {
  await page.setContent(`<body style="margin:0">${svg}</body>`);
  return page.evaluate(() => {
    const lengths = document.getAnimations().map((one) => {
      const { duration, direction } = one.effect!.getTiming();
      // One that goes and comes back is where it was after two.
      return Number(duration) * (direction?.startsWith("alternate") ? 2 : 1);
    });
    return [...new Set(lengths)];
  });
}

/** `svg` at each of `count` times of its loop, of `seconds`, as the `data:` URI of a PNG that is clear where the drawing is. */
export async function drawnFrames(page: Page, svg: string, seconds: number | undefined, count: number): Promise<string[]> {
  expect(seconds, "the picture has no loop").toBeDefined();
  const other = await page.context().newPage();
  await other.setContent(`<body style="margin:0">${svg}</body>`);
  const size = await other.evaluate(() => {
    const { width, height } = document.querySelector("svg")!.getBoundingClientRect();
    return { width, height };
  });
  await other.setViewportSize(size);
  const shots: string[] = [];
  for (let at = 0; at < count; at++) {
    await other.evaluate((time) => {
      // Laid out again: a line with a `non-scaling-stroke` keeps the width it had when it was, however it has turned since.
      const drawing = document.querySelector("svg")!;
      drawing.style.display = "none";
      drawing.getBoundingClientRect();
      drawing.style.display = "";
      for (const one of document.getAnimations()) {
        one.pause();
        one.currentTime = time;
      }
    }, (at * seconds! * 1000) / count);
    shots.push(`data:image/png;base64,${(await other.screenshot({ omitBackground: true })).toString("base64")}`);
  }
  await other.close();
  return shots;
}

/**
 * How far from its drawing the square of a frame that is farthest is, and where: its column and its row, of 16 pixels.
 * It is its mean colour that is compared, by its channel that is farthest: the encoding smooths the thinnest lines,
 * which changes each pixel and not what they add up to, and what another frame left adds to it.
 */
export type Apart = { frame: number; apart: number; square: [number, number] };

/**
 * The frames of the animated WebP `uri`, each as it is seen once it is painted on those before it, against `drawn`,
 * which has as many, or one for every so many of them. The picture may start at any of them: `start` is the one its
 * first frame is nearest to. `worst` has the farthest first. Both are compared over the colour `behind`.
 */
export const framesApart = (page: Page, uri: string, drawn: string[], behind: string): Promise<{ frames: number; start: number; worst: Apart[] }> =>
  page.evaluate(
    async ({ uri, drawn, behind }) => {
      const SIDE = 16;
      const pixelsOf = (source: CanvasImageSource, width: number, height: number) => {
        const context = new OffscreenCanvas(width, height).getContext("2d", { willReadFrequently: true })!;
        context.fillStyle = behind;
        context.fillRect(0, 0, width, height);
        context.drawImage(source, 0, 0);
        return context.getImageData(0, 0, width, height).data;
      };
      const shotOf = async (at: number) => {
        const image = new Image();
        image.src = drawn[at];
        await image.decode();
        return { width: image.width, height: image.height, pixels: pixelsOf(image, image.width, image.height) };
      };
      const { width, height } = await shotOf(0);
      const farthest = (one: Uint8ClampedArray, other: Uint8ClampedArray) => {
        const across = Math.ceil(width / SIDE);
        const sums = [0, 1, 2].map(() => new Float64Array(across * Math.ceil(height / SIDE)));
        let whole = 0;
        for (let y = 0; y < height; y++) {
          for (let x = 0; x < width; x++) {
            const at = 4 * (y * width + x);
            const square = Math.floor(y / SIDE) * across + Math.floor(x / SIDE);
            for (let channel = 0; channel < 3; channel++) {
              const difference = one[at + channel] - other[at + channel];
              sums[channel][square] += difference;
              whole += Math.abs(difference);
            }
          }
        }
        const far = Array.from(sums[0], (_, square) => Math.max(...sums.map((each) => Math.abs(each[square]))));
        const most = far.indexOf(Math.max(...far));
        return { whole, apart: far[most] / (SIDE * SIDE), square: [most % across, Math.floor(most / across)] as [number, number] };
      };
      const bytes = Uint8Array.from(atob(uri.split(",")[1]), (each) => each.charCodeAt(0));
      const decoder = new ImageDecoder({ data: bytes, type: "image/webp" });
      await decoder.tracks.ready;
      const frames = decoder.tracks.selectedTrack!.frameCount;
      const every = frames / drawn.length;
      let start = 0;
      const worst = [];
      for (let frame = 0; frame < frames; frame += every) {
        const { image } = await decoder.decode({ frameIndex: frame });
        if (image.displayWidth !== width || image.displayHeight !== height) throw new Error(`${image.displayWidth} × ${image.displayHeight}, and it is drawn at ${width} × ${height}`);
        const seen = pixelsOf(image, width, height);
        image.close();
        if (frame === 0) {
          const far: number[] = [];
          for (let at = 0; at < drawn.length; at++) far.push(farthest(seen, (await shotOf(at)).pixels).whole);
          start = far.indexOf(Math.min(...far));
        }
        const { apart, square } = farthest(seen, (await shotOf((start + frame / every) % drawn.length)).pixels);
        worst.push({ frame, apart, square });
      }
      return { frames, start: start * every, worst: worst.sort((one, other) => other.apart - one.apart) };
    },
    { uri, drawn, behind },
  );

/**
 * What changes in `drawn`, a drawing at several times: the width and the height of all of it, and how many of its
 * pixels are out of a disc as wide as the widest of the two, in the middle.
 */
export const changedIn = (page: Page, drawn: string[]): Promise<{ width: number; height: number; outside: number }> =>
  page.evaluate(async (shots) => {
    let first: Uint8ClampedArray | undefined;
    let changed: Uint8Array = new Uint8Array();
    let size = 0;
    for (const shot of shots) {
      const image = new Image();
      image.src = shot;
      await image.decode();
      const context = new OffscreenCanvas(image.width, image.height).getContext("2d")!;
      context.drawImage(image, 0, 0);
      const { data } = context.getImageData(0, 0, image.width, image.height);
      if (first === undefined) {
        first = data;
        size = image.width;
        changed = new Uint8Array(data.length / 4);
      }
      // A little: what is over the globe and can be seen through is smoothed again.
      for (let at = 0; at < data.length; at++) if (Math.abs(data[at] - first[at]) > 8) changed[at >> 2] = 1;
    }
    const places = [...changed.keys()].filter((at) => changed[at] === 1).map((at) => [at % size, Math.floor(at / size)]);
    if (places.length === 0) return { width: 0, height: 0, outside: 0 };
    const [left, top, right, bottom] = places.reduce(
      ([left, top, right, bottom], [x, y]) => [Math.min(left, x), Math.min(top, y), Math.max(right, x + 1), Math.max(bottom, y + 1)],
      [Infinity, Infinity, 0, 0],
    );
    const radius = Math.max(right - left, bottom - top) / 2 + 2;
    const isOut = ([x, y]: number[]) => Math.hypot(x + 0.5 - (left + right) / 2, y + 0.5 - (top + bottom) / 2) > radius;
    return { width: right - left, height: bottom - top, outside: places.filter(isOut).length };
  }, drawn);
