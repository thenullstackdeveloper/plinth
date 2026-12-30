import type { Meta, StoryObj } from "@storybook/react-vite";
import { expect, fn, mocked } from "storybook/test";

import { UnsavedDialog } from "./UnsavedDialog";

const meta = {
  title: "Components/UnsavedDialog",
  component: UnsavedDialog,
  parameters: { window: "settings" },
  args: { name: "raid", canSave: true, onSave: fn(), onDiscard: fn(), onStay: fn() },
  render: (args) => (
    <main className="settings-window">
      <UnsavedDialog {...args} />
    </main>
  ),
} satisfies Meta<typeof UnsavedDialog>;

export default meta;
type Story = StoryObj<typeof meta>;

export const Asked: Story = {
  play: async ({ canvas }) => {
    await expect(canvas.getByRole("dialog", { name: "There are unsaved changes in `raid`" })).toBeVisible();
    await expect(canvas.getAllByRole("button").map((button) => button.textContent)).toEqual([
      "Save",
      "Discard",
      "Stay here",
    ]);
    await expect(canvas.getByRole("button", { name: "Save" })).toHaveFocus();
  },
};

export const CannotBeSaved: Story = {
  args: { canSave: false },
  play: async ({ canvas }) => {
    await expect(canvas.getByRole("button", { name: "Save" })).toBeDisabled();
    await expect(canvas.getByRole("button", { name: "Discard" })).toHaveFocus();
  },
};

export const EachAnswerCallsItsOwn: Story = {
  tags: ["!dev", "!autodocs"],
  play: async ({ args, canvas, userEvent }) => {
    await userEvent.click(canvas.getByRole("button", { name: "Save" }));
    await userEvent.click(canvas.getByRole("button", { name: "Discard" }));
    await userEvent.click(canvas.getByRole("button", { name: "Stay here" }));
    for (const called of [args.onSave, args.onDiscard, args.onStay]) await expect(mocked(called)).toHaveBeenCalledOnce();
  },
};
