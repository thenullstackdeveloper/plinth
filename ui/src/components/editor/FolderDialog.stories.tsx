import type { Meta, StoryObj } from "@storybook/react-vite";
import { expect, fn, mocked } from "storybook/test";

import { FolderDialog } from "./FolderDialog";

const meta = {
  title: "Components/FolderDialog",
  component: FolderDialog,
  parameters: { window: "settings" },
  args: { name: "Nebla", onAccept: fn(), onCancel: fn() },
  render: (args) => (
    <main className="settings-window">
      <FolderDialog {...args} />
    </main>
  ),
} satisfies Meta<typeof FolderDialog>;

export default meta;
type Story = StoryObj<typeof meta>;

export const Asked: Story = {
  play: async ({ canvas }) => {
    const dialog = await canvas.findByRole("dialog");
    await expect(dialog).toBeVisible();
    await expect(dialog).toHaveAccessibleName(expect.stringContaining("Nebla"));
    // It is asked for the colours of a widget too.
    await expect(dialog).toHaveTextContent(/pictures/);
    await expect(dialog).toHaveTextContent(/colours/);
    await expect(canvas.getAllByRole("button").map((button) => button.textContent)).toEqual(["Save", "Cancel"]);
    await expect(canvas.getByRole("button", { name: "Save" })).toHaveFocus();
  },
};

export const EachAnswerCallsItsOwn: Story = {
  tags: ["!dev", "!autodocs"],
  play: async ({ args, canvas, userEvent }) => {
    await userEvent.click(await canvas.findByRole("button", { name: "Save" }));
    await expect(mocked(args.onAccept)).toHaveBeenCalledOnce();
    await expect(mocked(args.onCancel)).not.toHaveBeenCalled();
    await userEvent.click(canvas.getByRole("button", { name: "Cancel" }));
    await expect(mocked(args.onCancel)).toHaveBeenCalledOnce();
    await expect(mocked(args.onAccept)).toHaveBeenCalledOnce();
  },
};
