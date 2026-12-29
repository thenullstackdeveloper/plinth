import type { Meta, StoryObj } from "@storybook/react-vite";
import { expect } from "storybook/test";

import type { Location } from "../adapters/panelApi";
import { SidebarIndicator } from "./SidebarIndicator";

/** The root deck on page `pageIndex` (from 0) of `pageCount`, the page named `pageName`. */
function root(pageIndex: number, pageCount: number, pageName: string | null = null): Location {
  return { deck: "root", pageIndex, pageCount, trail: [], pageName };
}

/**
 * Inside the folders `names`, outermost first, on page `pageIndex` (from 0)
 * of `pageCount` of the last, the page named `pageName`. Each folder's id is
 * its name in lower case; Rust sends the name to show.
 */
function folder(names: string[], pageIndex: number, pageCount: number, pageName: string | null = null): Location {
  const trail = names.map((name) => ({ id: name.toLowerCase(), name }));
  return { deck: trail.at(-1)?.id ?? "root", pageIndex, pageCount, trail, pageName };
}

const meta = {
  title: "Components/SidebarIndicator",
  component: SidebarIndicator,
  // A docs page with the description of the component and of each prop.
  tags: ["autodocs"],
  args: { location: root(1, 3) },
  // Inside the sidebar's column, as in the panel: its width and padding
  // decide how many dots fit.
  decorators: [
    (Story) => (
      <aside className="sidebar" aria-label="Sidebar">
        <Story />
      </aside>
    ),
  ],
} satisfies Meta<typeof SidebarIndicator>;

export default meta;
type Story = StoryObj<typeof meta>;

/** The page dots the story renders. */
function dotsOf(canvasElement: HTMLElement): HTMLElement[] {
  return [...canvasElement.querySelectorAll<HTMLElement>(".sidebar-indicator__dot")];
}

/** The strip the story renders. */
function stripOf(canvasElement: HTMLElement): HTMLElement {
  const el = canvasElement.querySelector<HTMLElement>(".sidebar-indicator");
  if (!el) throw new Error("no .sidebar-indicator");
  return el;
}

export const ThreePagesOnTheSecond: Story = {
  name: "Dots",
  play: async ({ canvas, canvasElement }) => {
    const dots = dotsOf(canvasElement);
    await expect(dots).toHaveLength(3);
    await expect(dots.map((dot) => dot.hasAttribute("data-current"))).toEqual([false, true, false]);
    // The current dot takes `color.button.text.rest` #e6e8f0, the others `color.button.border` #626a90.
    await expect(getComputedStyle(dots[1]).backgroundColor).toBe("rgb(230, 232, 240)");
    await expect(getComputedStyle(dots[0]).backgroundColor).toBe("rgb(98, 106, 144)");
    await expect(canvas.getByRole("img", { name: "Page 2 of 3" })).toBe(stripOf(canvasElement));
  },
};

export const OnePageShowsNothing: Story = {
  tags: ["!dev", "!autodocs"],
  args: { location: root(0, 1) },
  play: async ({ canvas, canvasElement }) => {
    await expect(dotsOf(canvasElement)).toHaveLength(0);
    await expect(canvas.queryByRole("img")).toBeNull();
    await expect(stripOf(canvasElement).textContent).toBe("");
  },
};

export const NinePagesShowDots: Story = {
  tags: ["!dev", "!autodocs"],
  // 9·6 + 8·6 = 102px, inside the 112px the default sidebar leaves.
  args: { location: root(4, 9) },
  play: async ({ canvas, canvasElement }) => {
    await expect(dotsOf(canvasElement)).toHaveLength(9);
    await expect(canvas.queryByText("5/9")).toBeNull();
    await expect(canvas.getByRole("img", { name: "Page 5 of 9" })).toBeVisible();
  },
};

export const TenPagesShowACounter: Story = {
  name: "Counter",
  // 10·6 + 9·6 = 114px do not fit 112px.
  args: { location: root(2, 10) },
  play: async ({ canvas, canvasElement }) => {
    await expect(canvas.getByText("3/10")).toBeVisible();
    await expect(dotsOf(canvasElement)).toHaveLength(0);
    await expect(canvas.getByRole("img", { name: "Page 3 of 10" })).toBeVisible();
  },
};

export const TheStripIsTwentyFourPixelsHigh: Story = {
  tags: ["!dev", "!autodocs"],
  play: async ({ canvasElement }) => {
    // `size.sidebar-indicator.height` 24px, fixed in tokens.json.
    await expect(stripOf(canvasElement).getBoundingClientRect().height).toBe(24);
  },
};

/** The text the strip shows, its hidden parts left out. */
function shownText(canvasElement: HTMLElement): string {
  return stripOf(canvasElement).textContent ?? "";
}

export const ARootPageWithANameSaysIt: Story = {
  name: "Named page",
  args: { location: root(0, 3, "World") },
  play: async ({ canvas, canvasElement }) => {
    await expect(dotsOf(canvasElement)).toHaveLength(3);
    await expect(canvas.getByRole("img", { name: "Page 1 of 3: World" })).toBe(stripOf(canvasElement));
  },
};

export const InAFolderShowsItsPath: Story = {
  name: "Folder path",
  args: { location: folder(["Tools", "Marks"], 0, 2, "Party") },
  play: async ({ canvas, canvasElement }) => {
    await expect(shownText(canvasElement)).toBe("Tools › Marks · 1/2");
    await expect(dotsOf(canvasElement)).toHaveLength(0);
    await expect(canvas.getByRole("img", { name: "Folder Tools › Marks, page 1 of 2: Party" })).toBe(
      stripOf(canvasElement),
    );
  },
};

export const InSpanish: Story = {
  name: "In Spanish",
  parameters: { language: "es" },
  args: { location: folder(["Tools", "Marks"], 0, 2, "Party") },
  play: async ({ canvas, canvasElement }) => {
    // What is drawn is the template's names and figures, the same in every language.
    await expect(shownText(canvasElement)).toBe("Tools › Marks · 1/2");
    await expect(canvas.getByRole("img", { name: "Carpeta Tools › Marks, página 1 de 2: Party" })).toBe(
      stripOf(canvasElement),
    );
  },
};

export const AOnePageFolderHasNoCounter: Story = {
  tags: ["!dev", "!autodocs"],
  args: { location: folder(["Tools"], 0, 1) },
  play: async ({ canvas, canvasElement }) => {
    await expect(shownText(canvasElement)).toBe("Tools");
    await expect(canvas.getByRole("img", { name: "Folder Tools" })).toBe(stripOf(canvasElement));
  },
};

export const ALongPathKeepsTheCurrentFolder: Story = {
  tags: ["!dev", "!autodocs"],
  args: { location: folder(["Alpha", "Bravo", "Charlie", "Delta", "Echo"], 0, 2) },
  play: async ({ canvas, canvasElement }) => {
    const text = shownText(canvasElement);
    await expect(text.startsWith("… › ")).toBe(true);
    await expect(text.endsWith("Echo · 1/2")).toBe(true);
    // The path itself fits, uncut: the strip clips it (`overflow: hidden`),
    // so only the path's own widths show whether the ellipsis cut it.
    const strip = stripOf(canvasElement);
    const path = strip.querySelector<HTMLElement>(".sidebar-indicator__path");
    if (!path) throw new Error("no .sidebar-indicator__path");
    await expect(path.scrollWidth).toBeLessThanOrEqual(path.clientWidth);
    await expect(canvas.getByRole("img", { name: "Folder Alpha › Bravo › Charlie › Delta › Echo, page 1 of 2" })).toBe(
      strip,
    );
  },
};
