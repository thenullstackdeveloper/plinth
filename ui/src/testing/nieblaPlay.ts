import type { StoryContext } from "@storybook/react-vite";
import { expect, waitFor, within } from "storybook/test";

/** What the stories of the template `niebla` check once drawn: `Panel.stories.tsx` gives each its own. */
type Drawn = Pick<StoryContext, "canvas" | "canvasElement">;

/** What a story says of the template under the panel. */
const CAPTION =
  "For Enshrouded. Unofficial fan template, free, not affiliated with or endorsed by Keen Games. " +
  "Enshrouded is a trademark of Keen Games GmbH. All the drawings are original.";

/** The time on the clock: a story has none to read. */
const TIME = "21:36";

/** The labels seen on the keys, page and then sidebar, but the clock's. Lock and Switch side show only their icon. */
const PAGE_LABELS = ["Return to base", "Map", "Journal", "Crafting", "Backpack", "Character", "Skills"];
const SIDEBAR_LABELS = ["Quit"];

const MOVING = "data:image/webp;base64,";
const STILL = "data:image/png;base64,";

/** The panel itself, not the frame the stories draw it in. */
function panelOf(canvasElement: HTMLElement): HTMLElement {
  const panel = canvasElement.querySelector<HTMLElement>(".panel[data-side]");
  if (!panel) throw new Error("no .panel[data-side]");
  return panel;
}

/** The fog behind the panel and the bonfire of «Return to base» are two images, both starting with `prefix`. */
async function expectPictures({ canvas, canvasElement }: Drawn, prefix: string): Promise<void> {
  const fog = getComputedStyle(panelOf(canvasElement)).backgroundImage;
  // Only its start: the whole of it is megabytes, in a failure too.
  await expect(fog.slice(0, 40)).toContain(`url("${prefix}`);
  const bonfire = canvas
    .getByRole("button", { name: "Return to base" })
    .querySelector<HTMLImageElement>("img.plinth-button__image");
  if (!bonfire) throw new Error("«Return to base» has no image");
  await expect(bonfire.src.slice(0, 40)).toContain(prefix);
  await expect(fog.includes(bonfire.src), "the fog and the bonfire are the same image").toBe(false);
  // Drawn, not only named: an image that cannot be read has no width.
  await waitFor(() => expect(bonfire.naturalWidth).toBeGreaterThan(0));
}

/** The panel is `width` × `height`. */
async function expectSize(canvasElement: HTMLElement, width: number, height: number): Promise<void> {
  const box = panelOf(canvasElement).getBoundingClientRect();
  await expect({ width: box.width, height: box.height }).toEqual({ width, height });
}

/** The clock says the time of the stories. */
async function expectTime(canvas: Drawn["canvas"]): Promise<void> {
  const clock = canvas.getByRole("img", { name: TIME });
  await expect(clock.querySelector(".plinth-button__label")).toHaveTextContent(TIME);
}

/** The notice is read under the panel, and is no part of it. */
async function expectCaption({ canvas, canvasElement }: Drawn): Promise<void> {
  const caption = canvas.getByText(CAPTION);
  await expect(caption).toBeVisible();
  await expect(caption.closest(".panel")).toBeNull();
  await expect(caption.getBoundingClientRect().top).toBeGreaterThanOrEqual(
    panelOf(canvasElement).getBoundingClientRect().bottom,
  );
}

/**
 * The keys show their labels, each on one line. Two lines measure a hair under twice the `line-height`,
 * as the engine rounds each down, so one line is less than one and a half.
 */
async function expectLabelsOnOneLine(canvas: Drawn["canvas"]): Promise<void> {
  const labelsIn = (region: HTMLElement) => [...region.querySelectorAll<HTMLElement>(".plinth-button__label")];
  const page = labelsIn(canvas.getByRole("region", { name: "Page" }));
  const sidebar = labelsIn(canvas.getByRole("complementary", { name: "Sidebar" }));
  // The clock's is the last of the page.
  await expect(page.slice(0, -1).map((label) => label.textContent)).toEqual(PAGE_LABELS);
  await expect(sidebar.map((label) => label.textContent)).toEqual(SIDEBAR_LABELS);
  const wrapped = [...page, ...sidebar]
    .filter((label) => {
      const lineHeight = Number.parseFloat(getComputedStyle(label).lineHeight);
      // Written so that a `line-height` that is no number fails too.
      return !(label.getBoundingClientRect().height < 1.5 * lineHeight);
    })
    .map((label) => label.textContent);
  await expect(wrapped, "labels on more than one line").toEqual([]);
}

/** What both visible stories show: the pictures in motion, the time, and the notice under the panel. */
async function expectMoving(drawn: Drawn, width: number, height: number): Promise<void> {
  await expect(panelOf(drawn.canvasElement)).toHaveAttribute("data-plinth-theme", "cristal");
  await expectSize(drawn.canvasElement, width, height);
  await expectPictures(drawn, MOVING);
  await expectTime(drawn.canvas);
  // «Return to base» says under its name where it goes.
  const travel = within(drawn.canvas.getByRole("button", { name: "Return to base" }));
  await expect(travel.getByText("To the last altar")).toBeVisible();
  await expectCaption(drawn);
}

/** `Niebla`: the panel's window, in motion. */
export async function playNiebla({ canvas, canvasElement }: Drawn): Promise<void> {
  await expectMoving({ canvas, canvasElement }, 900, 300);
}

/** `NieblaFullScreen`: the whole of a 1920 × 480 display, in motion. */
export async function playNieblaFullScreen({ canvas, canvasElement }: Drawn): Promise<void> {
  await expectMoving({ canvas, canvasElement }, 1920, 480);
}

/** `NieblaStandsStill`: with Reduce motion on that display, the first frame of each picture, a PNG. */
export async function playNieblaStandsStill({ canvas, canvasElement }: Drawn): Promise<void> {
  await expectSize(canvasElement, 1920, 480);
  await expectPictures({ canvas, canvasElement }, STILL);
  await expectTime(canvas);
  await expectLabelsOnOneLine(canvas);
}

/** `NieblaStandsStillInTheWindow`: the smallest keys, where a label is likeliest to wrap. */
export async function playNieblaStandsStillInTheWindow({ canvas, canvasElement }: Drawn): Promise<void> {
  await expectSize(canvasElement, 900, 300);
  await expectPictures({ canvas, canvasElement }, STILL);
  await expectLabelsOnOneLine(canvas);
}
