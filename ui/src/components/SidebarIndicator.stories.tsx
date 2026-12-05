import type { Meta, StoryObj } from "@storybook/react-vite";
import { expect } from "storybook/test";

import type { Location } from "../adapters/panelApi";
import { SidebarIndicator } from "./SidebarIndicator";

/** The root deck on page `pageIndex` (from 0) of `pageCount`. */
function root(pageIndex: number, pageCount: number): Location {
  return { deck: "root", pageIndex, pageCount };
}

const meta = {
  component: SidebarIndicator,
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
  play: async ({ canvas, canvasElement }) => {
    const dots = dotsOf(canvasElement);
    await expect(dots).toHaveLength(3);
    await expect(dots.map((dot) => dot.hasAttribute("data-current"))).toEqual([false, true, false]);
    // The current dot takes `color.button.text` #e6e8f0, the others `color.button.border` #626a90.
    await expect(getComputedStyle(dots[1]).backgroundColor).toBe("rgb(230, 232, 240)");
    await expect(getComputedStyle(dots[0]).backgroundColor).toBe("rgb(98, 106, 144)");
    await expect(canvas.getByRole("img", { name: "Page 2 of 3" })).toBe(stripOf(canvasElement));
  },
};

export const OnePageShowsNothing: Story = {
  args: { location: root(0, 1) },
  play: async ({ canvas, canvasElement }) => {
    await expect(dotsOf(canvasElement)).toHaveLength(0);
    await expect(canvas.queryByRole("img")).toBeNull();
    await expect(stripOf(canvasElement).textContent).toBe("");
  },
};

export const NinePagesShowDots: Story = {
  // 9·6 + 8·6 = 102px, inside the 112px the default sidebar leaves.
  args: { location: root(4, 9) },
  play: async ({ canvas, canvasElement }) => {
    await expect(dotsOf(canvasElement)).toHaveLength(9);
    await expect(canvas.queryByText("5/9")).toBeNull();
    await expect(canvas.getByRole("img", { name: "Page 5 of 9" })).toBeVisible();
  },
};

export const TenPagesShowACounter: Story = {
  // 10·6 + 9·6 = 114px do not fit 112px.
  args: { location: root(2, 10) },
  play: async ({ canvas, canvasElement }) => {
    await expect(canvas.getByText("3/10")).toBeVisible();
    await expect(dotsOf(canvasElement)).toHaveLength(0);
    await expect(canvas.getByRole("img", { name: "Page 3 of 10" })).toBeVisible();
  },
};

export const TheStripIsTwentyFourPixelsHigh: Story = {
  play: async ({ canvasElement }) => {
    // `size.sidebar.indicator` 24px, fixed in tokens.json.
    await expect(stripOf(canvasElement).getBoundingClientRect().height).toBe(24);
  },
};
