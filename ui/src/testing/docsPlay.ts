import type { StoryContext } from "@storybook/react-vite";
import { expect, waitFor, within } from "storybook/test";

/** What the stories the docs take their pictures from check once drawn. */
type Drawn = Pick<StoryContext, "canvas" | "canvasElement">;

/** What the first row of `desktop/` reads: a story has no clock or load of its own. */
const READINGS = ["21:36", "CPU 12%", "RAM 41%"];

/** The folders of `desktop/`. A folder left without keys is not drawn, so all five need every launcher. */
const FOLDERS = ["Apps", "Games", "Browser", "Windows", "Media"];

/** The keys of the page `home` of `desktop/`, in order. */
const KEYS = ["Volume down", "Volume up", ...FOLDERS];

/** The labels drawn on the keys of `region`, in order. */
const labelsIn = (region: Element) =>
  [...region.querySelectorAll(".plinth-button__label")].map((label) => label.textContent);

/** The icons of `keys` are drawn: their images came with the view. */
async function expectIcons(keys: Element[]): Promise<void> {
  const without = keys.filter((key) => key.querySelector(".plinth-button__icon") === null);
  await expect(without.map((key) => key.textContent), "keys without their icon").toEqual([]);
}

/** `Desktop`: the template Plinth opens the first time, whole, in the panel's window. */
export async function playDesktop({ canvas, canvasElement }: Drawn): Promise<void> {
  const panel = canvasElement.querySelector(".panel[data-side]");
  if (!panel) throw new Error("no .panel[data-side]");
  const { width, height } = panel.getBoundingClientRect();
  await expect({ width, height }).toEqual({ width: 900, height: 300 });

  const region = canvas.getByRole("region", { name: "Page" });
  const page = within(region);
  for (const reading of READINGS) {
    await expect(page.getByRole("img", { name: reading })).toBeVisible();
  }
  for (const key of KEYS) {
    await expect(page.getByRole("button", { name: key })).toBeVisible();
  }
  await expect(labelsIn(region)).toEqual([...READINGS, ...KEYS]);
  await expectIcons(page.getAllByRole("button"));
}

/** `WithATouchScreen`: Plinth settings with three displays and `desktop/` in full screen on the touch one. */
export async function playWithATouchScreen({ canvas, canvasElement }: Drawn): Promise<void> {
  const map = within(await canvas.findByRole("group", { name: "Where the panel goes" }));
  const names = map.getAllByRole("radio").map((display) => display.getAttribute("aria-label"));
  await expect([...names].sort()).toEqual([
    "Main monitor, 2560 × 1440, main display",
    "Second monitor, 1920 × 1080",
    "Touch screen, 1920 × 480",
  ]);
  await expect(map.getByRole("radio", { name: "Touch screen, 1920 × 480" })).toBeChecked();
  await expect(canvas.getByRole("radio", { name: "Full screen" })).toBeChecked();
  await expect(canvas.getByText("Full screen on Touch screen")).toBeVisible();
  const language = await canvas.findByRole("combobox", { name: "Language" });
  await expect(within(language).getAllByRole("option")).toHaveLength(11);
  await expect(language).toHaveDisplayValue("System default (English)");
  await expect(await canvas.findByText(/^Languages: English, Spanish, .*, Korean$/)).toBeVisible();
  await expect(canvas.getByRole("radio", { name: "Fill screen" })).toBeChecked();
  await expect(canvas.getByText("Your panel fits up to 6 rows × 24 keys")).toBeVisible();

  // The small panel is hidden from the roles: it is only to look at.
  const small = await waitFor(() => {
    const page = canvasElement.querySelector('.panel-miniature [aria-label="Page"]');
    if (!page) throw new Error("no page in the small panel");
    return page;
  });
  await expect(labelsIn(small)).toEqual(expect.arrayContaining(KEYS));
  await expectIcons([...small.querySelectorAll("button")]);
}
