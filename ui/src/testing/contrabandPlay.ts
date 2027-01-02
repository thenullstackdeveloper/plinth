import type { StoryContext } from "@storybook/react-vite";
import { expect, waitFor, within } from "storybook/test";

/** What the stories of `contraband/` and of `contraband-dev/` check once drawn. */
type Drawn = Pick<StoryContext, "canvas" | "canvasElement">;

/** One of the two templates, with what its page `home` shows. */
type Workshop = {
  /** The size of the picture behind the panel, in pixels. */
  behind: number[];
  /** The keys whose picture moves, with its size in pixels. */
  moving: Record<string, number[]>;
  /** The names seen on the keys, but the time and the meters. */
  names: string[];
  /** The keys told by their icon alone. */
  onlyIcon: string[];
};

const CONTRABAND: Workshop = {
  behind: [1920, 480],
  moving: { Browser: [310, 410], Apps: [344, 339], Media: [344, 339] },
  names: ["Browser", "Apps", "Games", "Windows", "Media"],
  onlyIcon: ["Volume down", "Volume up"],
};

const CONTRABAND_DEV: Workshop = {
  behind: [1920, 480],
  moving: { Agents: [353, 231], Tabs: [353, 231], Panes: [353, 231] },
  names: [
    ...["Previous agent", "Agents", "Next agent", "Spaces", "Tabs", "Panes"],
    ...["Terminal", "Claude", "New worktree", "Open worktree", "Previous tab", "Next tab", "Changes"],
  ],
  onlyIcon: ["1Password", "Slack", "Volume down", "Volume up"],
};

/** The time on the clock, and what the processor and the memory are at: a story has no computer to read. */
const TIME = "21:36";
const METERS = [
  { role: "button", name: "CPU" },
  { role: "meter", name: "RAM" },
] as const;
const READS = /^46\s?%$/;

/** What is read under «Contraband Dev». */
const CAPTION =
  "For herdr-app. It is copied by hand to the folder of templates, and its keys send the shortcuts of who made it.";

const WINDOW = { width: 900, height: 300 };
const DISPLAY = { width: 1920, height: 480 };

const MOVING = "data:image/webp;base64,";
const STILL = "data:image/png;base64,";

/** The panel itself, not the frame the stories draw it in. */
function panelOf(canvasElement: HTMLElement): HTMLElement {
  const panel = canvasElement.querySelector<HTMLElement>(".panel[data-side]");
  if (!panel) throw new Error("no .panel[data-side]");
  return panel;
}

/** The size of the picture at `uri`, which cannot be read if it has none. */
async function sizeOf(uri: string): Promise<number[]> {
  const image = new Image();
  image.src = uri;
  await image.decode();
  return [image.naturalWidth, image.naturalHeight];
}

/** What is behind the panel and the pieces that move are there whole, each its own, and all start with `prefix`. */
async function expectPictures({ canvas, canvasElement }: Drawn, { behind, moving }: Workshop, prefix: string): Promise<void> {
  const city = /^url\("(data:[^"]+)"\)/.exec(getComputedStyle(panelOf(canvasElement)).backgroundImage)?.[1] ?? "";
  // Only its start: the whole of it is megabytes, in a failure too.
  const starts: Record<string, string> = { "behind the panel": city.slice(0, prefix.length) };
  const uris = [city];
  const page = within(canvas.getByRole("region", { name: "Page" }));
  for (const name of Object.keys(moving)) {
    const picture = page.getByRole("button", { name }).querySelector<HTMLImageElement>("img.plinth-button__image");
    starts[name] = picture?.src.slice(0, prefix.length) ?? "no picture";
    uris.push(picture?.src ?? "");
  }
  await expect(starts).toEqual(Object.fromEntries(Object.keys(starts).map((name) => [name, prefix])));
  await expect(new Set(uris).size, "two of them are the same picture").toBe(uris.length);
  await expect(await Promise.all(uris.map(sizeOf))).toEqual([behind, ...Object.values(moving)]);
}

/** The clock and the two meters read what the stories say, and each meter has its drawing. */
async function expectReadings({ canvas }: Drawn): Promise<void> {
  const page = within(canvas.getByRole("region", { name: "Page" }));
  await expect(page.getByRole("img", { name: TIME })).toBeVisible();
  for (const { role, name } of METERS) {
    const key = page.getByRole(role, { name: new RegExp(`^${name}\\b`) });
    await expect(key).toBeVisible();
    await expect(key.querySelector(".plinth-button__value")?.textContent, name).toMatch(READS);
    const drawing = () => [...key.querySelectorAll("*")].find((each) => each.shadowRoot !== null)?.shadowRoot?.querySelector("svg");
    // It may come after its texts.
    await waitFor(() => expect(drawing()?.getBoundingClientRect().width ?? 0, `the bar of ${name}`).toBeGreaterThan(0));
  }
}

/** Every key has its picture, those with a name show it and the others have their icon. */
async function expectKeys({ canvas }: Drawn, { names, onlyIcon }: Workshop): Promise<void> {
  const region = canvas.getByRole("region", { name: "Page" });
  const keys = [...region.querySelectorAll(".plinth-button")];
  const without = keys.filter((key) => key.querySelector(".plinth-button__image") === null).map((key) => key.textContent);
  await expect(without, "keys without their picture").toEqual([]);
  const seen = [...region.querySelectorAll(".plinth-button__label")]
    .filter((label) => label.getBoundingClientRect().width > 0)
    .map((label) => label.textContent);
  await expect(seen.sort()).toEqual([TIME, ...METERS.map(({ name }) => name), ...names].sort());
  for (const name of onlyIcon) {
    const key = within(region).getByRole("button", { name });
    await expect(key.querySelector(".plinth-button__icon"), `the icon of ${name}`).not.toBeNull();
  }
}

/** The page `home` of `of`, whole, in a panel of `size`, with pictures that start with `prefix`. */
async function expectHome(drawn: Drawn, of: Workshop, size: { width: number; height: number }, prefix: string): Promise<void> {
  const { width, height } = panelOf(drawn.canvasElement).getBoundingClientRect();
  await expect({ width, height }).toEqual(size);
  await expectKeys(drawn, of);
  await expectReadings(drawn);
  await expectPictures(drawn, of, prefix);
}

/** `Contraband`: the panel's window, in motion. */
export async function playContraband({ canvas, canvasElement }: Drawn): Promise<void> {
  await expectHome({ canvas, canvasElement }, CONTRABAND, WINDOW, MOVING);
}

/** `ContrabandFullScreen`: the whole of a 1920 × 480 display, in motion. */
export async function playContrabandFullScreen({ canvas, canvasElement }: Drawn): Promise<void> {
  await expectHome({ canvas, canvasElement }, CONTRABAND, DISPLAY, MOVING);
}

/** `ContrabandStandsStill`: with Reduce motion, the first frame of each picture, a PNG as big as it. */
export async function playContrabandStandsStill({ canvas, canvasElement }: Drawn): Promise<void> {
  await expectHome({ canvas, canvasElement }, CONTRABAND, WINDOW, STILL);
}

/** `ContrabandDev`: on that display, in motion, and under it what it is for and that it is copied by hand. */
export async function playContrabandDev({ canvas, canvasElement }: Drawn): Promise<void> {
  await expectHome({ canvas, canvasElement }, CONTRABAND_DEV, DISPLAY, MOVING);
  const caption = canvas.getByText(CAPTION);
  await expect(caption).toBeVisible();
  await expect(caption.closest(".panel"), "it is no part of the panel").toBeNull();
  await expect(caption.getBoundingClientRect().top).toBeGreaterThanOrEqual(panelOf(canvasElement).getBoundingClientRect().bottom);
}
