import type { Meta, StoryObj } from "@storybook/react-vite";
import { expect, fn, mocked } from "storybook/test";

import { Choices } from "./Choices";

const meta = {
  title: "Components/Choices",
  component: Choices,
  parameters: { window: "settings" },
  args: {
    name: "What it does",
    options: [
      { value: "key", name: "Key" },
      { value: "app", name: "Open an app" },
      { value: "plinth", name: "From Plinth", why: "That can only go in the tap." },
    ],
    chosen: "key",
    onChoose: fn(),
  },
  render: (args) => (
    <main className="settings-window">
      <Choices {...args} />
    </main>
  ),
} satisfies Meta<typeof Choices>;

export default meta;
type Story = StoryObj<typeof meta>;

export const OneBarred: Story = {
  play: async ({ args, canvas, userEvent }) => {
    await expect(canvas.getByText("That can only go in the tap.")).toBeVisible();
    await userEvent.click(canvas.getByRole("button", { name: "From Plinth" }));
    await userEvent.click(canvas.getByRole("button", { name: "Key" }));
    await expect(args.onChoose).not.toHaveBeenCalled();
    await userEvent.click(canvas.getByRole("button", { name: "Open an app" }));
    await expect(mocked(args.onChoose).mock.calls).toEqual([["app"]]);
  },
};

export const Disabled: Story = { args: { disabled: true } };
