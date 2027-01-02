import { expect, type Page } from "@playwright/test";

/** What the tests ask of the controls a sidebar is drawn with: those of Night Shift and those of Contraband. */

/** What `page` shows, as the `data:` URI of a PNG. */
export const shotOf = async (page: Page, clip?: { x: number; y: number; width: number; height: number }): Promise<string> =>
  `data:image/png;base64,${(await page.screenshot({ clip })).toString("base64")}`;

/** Each of `names` of `drawing`, of `size` pixels, as its picture is, and its sign alone, in white on black, where it is in it. */
export async function drawnControls<Name extends string>(
  page: Page,
  drawing: Record<string, string>,
  names: readonly Name[],
  size: { width: number; height: number },
): Promise<{ whole: Record<Name, string>; signs: Record<Name, string> }> {
  const other = await page.context().newPage();
  await other.setViewportSize(size);
  const [whole, signs]: Partial<Record<Name, string>>[] = [{}, {}];
  for (const name of names) {
    expect(drawing[name], `${name} is drawn`).toBeDefined();
    await other.setContent(`<body style="margin:0">${drawing[name]}</body>`);
    whole[name] = await shotOf(other);
    // The last one: those before it are its shadow and its light.
    await other.evaluate(() => {
      const svg = document.querySelector("svg")!;
      const sign = [...svg.querySelectorAll<SVGGElement>(".sign")].at(-1)!;
      const { a, b, c, d, e, f } = sign.getCTM()!;
      const alone = sign.cloneNode(true) as SVGGElement;
      alone.setAttribute("transform", `matrix(${a} ${b} ${c} ${d} ${e} ${f})`);
      for (const part of [alone, ...alone.querySelectorAll("*")]) {
        for (const paint of ["stroke", "fill"]) if (![null, "none"].includes(part.getAttribute(paint))) part.setAttribute(paint, "#fff");
      }
      svg.replaceChildren(alone);
      document.body.style.background = "#000";
    });
    signs[name] = await shotOf(other);
  }
  await other.close();
  return { whole: whole as Record<Name, string>, signs: signs as Record<Name, string> };
}

/** The sign of a control as the browser paints it on its key. */
export type SeenSign = {
  /** How much of the sign is seen, of 1. */
  share: number;
  /** The pixels from the sign to the nearest edge of its key. */
  margin: number;
  /** The contrast of the sign with what is 4 px or less from it, but for the darkest and the lightest twentieth. */
  contrast: number;
};

/**
 * What is seen of a sign on its key: `painted` is the key, `sign` the same with only the sign in its picture, and
 * `drawn` the sign as it is drawn, whole. It is measured on what the browser paints: a canvas makes a picture smaller
 * in another way, and gives up to a fourth less.
 */
export const seenSign = (page: Page, painted: string, sign: string, drawn: string): Promise<SeenSign> =>
  page.evaluate(
    async (uris) => {
      const [key, mask, whole] = await Promise.all(
        uris.map(async (uri) => {
          const image = new Image();
          image.src = uri;
          await image.decode();
          const { width, height } = image;
          const context = new OffscreenCanvas(width, height).getContext("2d")!;
          context.drawImage(image, 0, 0);
          return { width, height, data: context.getImageData(0, 0, width, height).data };
        }),
      );
      const { width, height } = key;
      // Without what is almost black: around the picture there is the border of the key, and its shadow.
      const weigh = ({ data }: { data: Uint8ClampedArray }) => data.reduce((sum, value, at) => (at % 4 === 0 && value > 32 ? sum + value : sum), 0);
      // The picture covers what is inside the border of the key, of 1 px.
      const scale = Math.max((width - 2) / whole.width, (height - 2) / whole.height);
      const linear = (value: number) => (value / 255 <= 0.04045 ? value / 255 / 12.92 : ((value / 255 + 0.055) / 1.055) ** 2.4);
      const light = (at: number) => 0.2126 * linear(key.data[at]) + 0.7152 * linear(key.data[at + 1]) + 0.0722 * linear(key.data[at + 2]);
      const [inside, around]: number[][] = [[], []];
      let margin = Infinity;
      for (let y = 0; y < height; y++) {
        for (let x = 0; x < width; x++) {
          const at = 4 * (y * width + x);
          if (mask.data[at] > 128) margin = Math.min(margin, x, y, width - 1 - x, height - 1 - y);
          if (mask.data[at] > 250) inside.push(light(at));
          if (mask.data[at] >= 3) continue;
          let isNear = false;
          for (let row = Math.max(0, y - 4); row <= Math.min(height - 1, y + 4); row++) {
            for (let col = Math.max(0, x - 4); col <= Math.min(width - 1, x + 4); col++) isNear ||= mask.data[4 * (row * width + col)] > 128;
          }
          if (isNear) around.push(light(at));
        }
      }
      if (inside.length === 0 || around.length === 0) throw new Error("no sign is seen");
      const mean = inside.reduce((sum, one) => sum + one, 0) / inside.length;
      around.sort((one, other) => one - other);
      const against = [0.05, 0.95].map((share) => {
        const other = around[Math.floor(around.length * share)];
        return (Math.max(mean, other) + 0.05) / (Math.min(mean, other) + 0.05);
      });
      return { share: weigh(mask) / (weigh(whole) * scale ** 2), margin, contrast: Math.min(...against) };
    },
    [painted, sign, drawn],
  );

/** How much a channel of the picture `one` differs from the same of `other`, in the mean. */
export const apart = (page: Page, one: string, other: string): Promise<number> =>
  page.evaluate(
    async (uris) => {
      const [a, b] = await Promise.all(
        uris.map(async (uri) => {
          const image = new Image();
          image.src = uri;
          await image.decode();
          const context = new OffscreenCanvas(image.width, image.height).getContext("2d")!;
          context.drawImage(image, 0, 0);
          return context.getImageData(0, 0, image.width, image.height).data;
        }),
      );
      if (a.length !== b.length) return Infinity;
      return a.reduce((sum, value, at) => sum + Math.abs(value - b[at]), 0) / a.length;
    },
    [one, other],
  );
