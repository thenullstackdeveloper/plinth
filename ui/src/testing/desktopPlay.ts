import type { StoryContext } from "@storybook/react-vite";
import { expect, within } from "storybook/test";

/** What the stories of the built-in `desktop/` check of its pictures once drawn. */
type Drawn = Pick<StoryContext, "canvas" | "canvasElement">;

/** The folders whose key has a moving picture, with its size in pixels. */
const MOVING_KEYS = {
  Browser: [432, 456],
  Games: [420, 444],
  Windows: [420, 444],
  Media: [420, 444],
};
/** The cabin behind the panel, in pixels. */
const CABIN = [1920, 480];

const MOVING = "data:image/webp;base64,";
const STILL = "data:image/png;base64,";

/** The size of the picture at `uri`, which cannot be read if it has none. */
async function sizeOf(uri: string): Promise<number[]> {
  const image = new Image();
  image.src = uri;
  await image.decode();
  return [image.naturalWidth, image.naturalHeight];
}

/** The cabin and the pictures of those four folders are there whole, each its own, and all start with `prefix`. */
async function expectPictures({ canvas, canvasElement }: Drawn, prefix: string): Promise<void> {
  const panel = canvasElement.querySelector<HTMLElement>(".panel[data-side]");
  if (!panel) throw new Error("no .panel[data-side]");
  const cabin = /^url\("(data:[^"]+)"\)/.exec(getComputedStyle(panel).backgroundImage)?.[1] ?? "";
  // Only its start: the whole of it is megabytes, in a failure too.
  const starts: Record<string, string> = { cabin: cabin.slice(0, prefix.length) };
  const uris = [cabin];
  const page = within(canvas.getByRole("region", { name: "Page" }));
  for (const name of Object.keys(MOVING_KEYS)) {
    const picture = page.getByRole("button", { name }).querySelector<HTMLImageElement>("img.plinth-button__image");
    starts[name] = picture?.src.slice(0, prefix.length) ?? "no picture";
    uris.push(picture?.src ?? "");
  }
  await expect(starts).toEqual(Object.fromEntries(Object.keys(starts).map((name) => [name, prefix])));
  await expect(new Set(uris).size, "two of them are the same picture").toBe(uris.length);
  const sizes = await Promise.all(uris.map(sizeOf));
  await expect(sizes).toEqual([CABIN, ...Object.values(MOVING_KEYS)]);
}

/** `Desktop`: the cabin and the machines of its folders move. */
export const playDesktopMoves = (drawn: Drawn): Promise<void> => expectPictures(drawn, MOVING);

/** `DesktopStandsStill`: with Reduce motion, the first frame of each one, a PNG as big as it. */
export const playDesktopStandsStill = (drawn: Drawn): Promise<void> => expectPictures(drawn, STILL);
