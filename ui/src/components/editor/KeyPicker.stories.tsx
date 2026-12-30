import type { Meta, StoryObj } from "@storybook/react-vite";
import { expect, fn, mocked } from "storybook/test";

import { useKeyLabels } from "../../keyNames";
import { KeyPicker } from "./KeyPicker";

const meta = {
  title: "Components/KeyPicker",
  component: KeyPicker,
  parameters: { window: "settings" },
  args: { keys: "shift+m", onKeys: fn(), onClose: fn() },
  beforeEach: () => useKeyLabels.setState({ labels: {} }),
  render: (args) => (
    <main className="settings-window">
      <KeyPicker {...args} />
    </main>
  ),
} satisfies Meta<typeof KeyPicker>;

export default meta;
type Story = StoryObj<typeof meta>;

export const EveryKey: Story = {
  play: async ({ canvas }) => {
    await expect(canvas.getByRole("dialog", { name: "Choose a key" })).toBeVisible();
    await expect(canvas.getAllByRole("group")).toHaveLength(9);
    await expect(canvas.getAllByRole("button", { name: "Shift" })[0]).toHaveAttribute("aria-pressed", "true");
  },
};

export const SpanishKeyboard: Story = {
  beforeEach: () => useKeyLabels.setState({ labels: { ";": "ñ", "`": "º", "\\": "ç" } }),
  play: async ({ args, canvas, userEvent }) => {
    await userEvent.type(canvas.getByRole("searchbox"), "ñ");
    await userEvent.click(canvas.getByRole("button", { name: "Ñ" }));
    await expect(mocked(args.onKeys).mock.calls).toEqual([["shift+;"]]);
    await expect(mocked(args.onClose)).toHaveBeenCalledOnce();
  },
};

export const NoneFound: Story = {
  play: async ({ canvas, userEvent }) => {
    await userEvent.type(canvas.getByRole("searchbox"), "nothing");
    await expect(canvas.getByText("No key matches.")).toBeVisible();
  },
};
