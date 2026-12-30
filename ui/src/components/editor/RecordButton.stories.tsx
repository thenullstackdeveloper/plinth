import type { Meta, StoryObj } from "@storybook/react-vite";
import { expect, fn, mocked } from "storybook/test";

import { RecordButton } from "./RecordButton";

const meta = {
  title: "Components/RecordButton",
  component: RecordButton,
  parameters: { window: "settings" },
  args: { hasRoom: true, onKey: fn(), onRefused: fn() },
  render: (args) => (
    <main className="settings-window">
      <RecordButton {...args} />
    </main>
  ),
} satisfies Meta<typeof RecordButton>;

export default meta;
type Story = StoryObj<typeof meta>;

export const Recording: Story = {
  play: async ({ args, canvas, userEvent }) => {
    await userEvent.click(canvas.getByRole("button", { name: "Record keys" }));
    await userEvent.keyboard("[KeyC]{Shift>}[KeyB]{/Shift}[Escape]");
    await expect(mocked(args.onKey).mock.calls.map(([key]) => key)).toEqual(["c", "shift+b", "esc"]);
    await expect(canvas.getByRole("button", { name: "Stop recording" })).toHaveAttribute("aria-pressed", "true");
  },
};

export const NoRoom: Story = { args: { hasRoom: false } };
