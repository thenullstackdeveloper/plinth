import type { Meta, StoryObj } from "@storybook/react-vite";
import { expect } from "storybook/test";

import { WithNames } from "./WithNames";

const meta = { title: "Components/WithNames", component: WithNames } satisfies Meta<typeof WithNames>;

export default meta;
type Story = StoryObj<typeof meta>;

/** The names marked as code in the story. */
const names = (canvas: HTMLElement) => [...canvas.querySelectorAll("code")].map((name) => name.textContent);

export const Names: Story = {
  args: { text: "`raid` did not load: missing `id` in `/pages/0`" },
  play: async ({ canvasElement }) => {
    await expect(canvasElement.textContent).toBe("raid did not load: missing id in /pages/0");
    await expect(names(canvasElement)).toEqual(["raid", "id", "/pages/0"]);
  },
};

export const AMarkWithoutItsPair: Story = {
  name: "Without its pair",
  args: { text: "`raid` did not load: missing `id" },
  play: async ({ canvasElement }) => {
    await expect(canvasElement.textContent).toBe("raid did not load: missing `id");
    await expect(names(canvasElement)).toEqual(["raid"]);
  },
};

export const AnEmptyName: Story = {
  args: { text: "`` is not a valid page id: use `_`" },
  play: async ({ canvasElement }) => {
    await expect(canvasElement.textContent).toBe("`` is not a valid page id: use _");
    await expect(names(canvasElement)).toEqual(["_"]);
  },
};
