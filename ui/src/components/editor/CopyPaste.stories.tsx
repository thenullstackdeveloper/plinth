import type { Meta, StoryObj } from "@storybook/react-vite";
import { expect, fn, mocked } from "storybook/test";

import { DEFAULT_EDITOR } from "../../../e2e/fakeBackend";
import { CopyPaste } from "./CopyPaste";
import { saying } from "../../testing/saying";

const { template } = DEFAULT_EDITOR;
const [MAP] = template.buttons;

const meta = {
  title: "Components/CopyPaste",
  component: CopyPaste,
  parameters: { window: "settings" },
  args: { template, button: MAP, gesture: "tap", copied: null, onCopy: fn(), onPaste: fn() },
  render: (args) => (
    <main className="settings-window">
      <CopyPaste {...args} />
    </main>
  ),
} satisfies Meta<typeof CopyPaste>;

export default meta;
type Story = StoryObj<typeof meta>;

export const NothingCopied: Story = {
  play: async ({ args, canvas, userEvent }) => {
    await userEvent.click(canvas.getByRole("button", { name: "Paste" }));
    await expect(args.onPaste).not.toHaveBeenCalled();
    await userEvent.click(canvas.getByRole("button", { name: "Copy" }));
    await expect(mocked(args.onCopy).mock.calls).toEqual([[MAP.tap]]);
  },
};

export const NotInTemplate: Story = {
  args: { copied: { kind: "app", action: "app.go_to_page:spells" } },
  play: async ({ canvas }) => {
    await expect(canvas.getByText(saying("This template does not have spells."))).toBeVisible();
  },
};

export const ReadyToPaste: Story = {
  args: { copied: { kind: "keys", keys: ["n"] } },
  play: async ({ args, canvas, userEvent }) => {
    await userEvent.click(canvas.getByRole("button", { name: "Paste" }));
    await expect(mocked(args.onPaste).mock.calls).toEqual([[{ kind: "keys", keys: ["n"] }]]);
  },
};
