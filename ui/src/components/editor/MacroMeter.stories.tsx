import type { Meta, StoryObj } from "@storybook/react-vite";
import { expect } from "storybook/test";

import { MacroMeter } from "./MacroMeter";

const meta = {
  title: "Components/MacroMeter",
  component: MacroMeter,
  parameters: { window: "settings" },
  args: { steps: [{ kind: "wait", ms: 1200 }, { kind: "keys", keys: ["c"], holdMs: null }] },
  render: (args) => (
    <main className="settings-window">
      <MacroMeter {...args} />
    </main>
  ),
} satisfies Meta<typeof MacroMeter>;

export default meta;
type Story = StoryObj<typeof meta>;

export const Within: Story = {
  play: async ({ canvas }) => {
    await expect(canvas.getByText("1200 of 3000 ms")).toBeVisible();
  },
};

export const TooLong: Story = {
  args: { steps: [{ kind: "wait", ms: 3000 }, { kind: "keys", keys: ["shift+c"], holdMs: null }] },
  play: async ({ canvas, canvasElement }) => {
    await expect(canvas.getByText("3120 of 3000 ms")).toBeVisible();
    await expect(canvasElement.querySelector(".macro-meter")).toHaveAttribute("data-over");
  },
};
