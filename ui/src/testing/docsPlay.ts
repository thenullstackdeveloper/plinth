import type { StoryContext } from "@storybook/react-vite";
import { expect, waitFor, within } from "storybook/test";

import { dotsIn } from "../../e2e/radar";

/** What the stories the docs take their pictures from check once drawn. */
type Drawn = Pick<StoryContext, "canvas" | "canvasElement">;

/** The clock of `desktop/`, which only shows: a story has none of its own. */
const CLOCK = "21:36";

/** Its two meters: that of the processor is a button, which opens the Task Manager, and that of the memory only shows. */
const METERS = [
  { role: "button", name: "CPU", says: /^46\s?%$/, dots: 4 },
  { role: "meter", name: "RAM", says: /^82\s?%$/, dots: 8 },
] as const;

/** The folders of `desktop/`. A folder left without keys is not drawn, so all five need every launcher. */
const FOLDERS = ["Apps", "Games", "Browser", "Windows", "Media"];

/** The keys of the volume, told by their icon alone: they had their name on them before. */
const VOLUME = ["Volume down", "Volume up"];

/** The labels drawn on the keys of `region`, sorted. */
const labelsIn = (region: Element) =>
  [...region.querySelectorAll(".plinth-button__label")].map((label) => label.textContent).sort();

/**
 * Every key of `region` has its picture and those of the volume their icon too: their images came
 * with the view. The keys had an icon before, and those of the folders have only their picture now.
 */
async function expectPictures(region: Element): Promise<void> {
  const keys = [...region.querySelectorAll(".plinth-button")];
  const without = (part: string) => keys.filter((key) => key.querySelector(part) === null).map((key) => key.textContent);
  await expect(without(".plinth-button__image"), "keys without their picture").toEqual([]);
  const icons = keys.filter((key) => key.querySelector(".plinth-button__icon") !== null);
  await expect(icons.map((key) => key.textContent).sort(), "keys with an icon").toEqual(VOLUME);
}

/** Each of its two meters says its number under its name, and has its radar, with a dot for each ten. */
async function expectMeters(keys: Element[]): Promise<void> {
  for (const { name, says, dots } of METERS) {
    const key = keys.find((one) => one.querySelector(".plinth-button__label")?.textContent === name);
    await expect(key?.querySelector(".plinth-button__value")?.textContent, name).toMatch(says);
    // Its drawing may come after its texts.
    await waitFor(() => expect((dotsIn(key!) ?? []).filter(({ seen }) => seen === "yes").length, `the dots of ${name}`).toBe(dots));
  }
}

/** `Desktop`: the template Plinth opens the first time, whole, in the panel's window. */
export async function playDesktop({ canvas, canvasElement }: Drawn): Promise<void> {
  const panel = canvasElement.querySelector(".panel[data-side]");
  if (!panel) throw new Error("no .panel[data-side]");
  const { width, height } = panel.getBoundingClientRect();
  await expect({ width, height }).toEqual({ width: 900, height: 300 });

  const region = canvas.getByRole("region", { name: "Page" });
  const page = within(region);
  await expect(page.getByRole("img", { name: CLOCK })).toBeVisible();
  for (const key of [...VOLUME, ...FOLDERS]) {
    await expect(page.getByRole("button", { name: key })).toBeVisible();
  }
  await expectMeters([...region.querySelectorAll(".plinth-button")]);
  for (const { role, name } of METERS) await expect(page.getByRole(role, { name: new RegExp(`^${name}\\b`) })).toBeVisible();
  await expect(labelsIn(region)).toEqual([CLOCK, ...METERS.map(({ name }) => name), ...FOLDERS].sort());
  await expectPictures(region);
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
  await expect(labelsIn(small)).toEqual(expect.arrayContaining(FOLDERS));
  await expectPictures(small);
  await expectMeters([...small.querySelectorAll(".plinth-button")]);
}
