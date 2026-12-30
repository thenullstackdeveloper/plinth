import type { Meta, StoryObj } from "@storybook/react-vite";
import { expect, fn, mocked } from "storybook/test";

import { StateTabs } from "./StateTabs";

const EIGHT = [90, 80, 70, 60, 40, 30, 20, 10].map((limit, face) => ({ face, name: `${face < 4 ? "above" : "below"} ${limit}` }));

const meta = {
  title: "Components/StateTabs",
  component: StateTabs,
  parameters: { window: "settings" },
  args: {
    states: [
      { face: null, name: "Off" },
      { face: 0, name: "On" },
    ],
    chosen: null,
    onChoose: fn(),
  },
  render: (args) => (
    <main className="settings-window">
      <StateTabs {...args} />
    </main>
  ),
} satisfies Meta<typeof StateTabs>;

export default meta;
type Story = StoryObj<typeof meta>;

export const TwoStates: Story = {
  play: async ({ args, canvas, userEvent }) => {
    await expect(canvas.getByRole("group", { name: "State" })).toBeVisible();
    await expect(canvas.getByRole("button", { name: "Off" })).toHaveAttribute("aria-pressed", "true");
    await expect(canvas.getByRole("button", { name: "On" })).toHaveAttribute("aria-pressed", "false");
    await userEvent.click(canvas.getByRole("button", { name: "On" }));
    await expect(mocked(args.onChoose).mock.calls).toEqual([[0]]);
  },
};

export const BothWritten: Story = {
  args: {
    states: [
      { face: null, name: "In both" },
      { face: 1, name: "Off" },
      { face: 0, name: "On" },
    ],
    chosen: 0,
  },
  play: async ({ args, canvas, userEvent }) => {
    await expect(canvas.getAllByRole("button")).toHaveLength(3);
    await expect(canvas.getByRole("button", { name: "On" })).toHaveAttribute("aria-pressed", "true");
    // The first of the list is not the first of the row, and the button itself is none of them.
    await userEvent.click(canvas.getByRole("button", { name: "Off" }));
    await userEvent.click(canvas.getByRole("button", { name: "In both" }));
    await expect(mocked(args.onChoose).mock.calls).toEqual([[1], [null]]);
  },
};

export const EightLimits: Story = {
  args: { states: [{ face: null, name: "Normal" }, ...EIGHT], chosen: 0 },
  play: async ({ args, canvas, userEvent }) => {
    const list = canvas.getByRole("combobox", { name: "State" });
    await expect(list).toHaveDisplayValue("above 90");
    await expect(canvas.queryByRole("button")).toBeNull();
    await userEvent.selectOptions(list, "below 10");
    await userEvent.selectOptions(list, "Normal");
    await expect(mocked(args.onChoose).mock.calls).toEqual([[7], [null]]);
  },
};
