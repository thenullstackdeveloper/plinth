import type { Meta, StoryObj } from "@storybook/react-vite";
import { expect, fn, mocked } from "storybook/test";

import { KeyField } from "./KeyField";

const meta = {
  title: "Components/KeyField",
  component: KeyField,
  parameters: { window: "settings" },
  args: { keys: "shift+m", onKeys: fn() },
  // Alone in its window, whose colours and letters it takes.
  render: (args) => (
    <main className="settings-window">
      <KeyField {...args} />
    </main>
  ),
} satisfies Meta<typeof KeyField>;

export default meta;
type Story = StoryObj<typeof meta>;

export const WithModifiers: Story = {
  play: async ({ canvas }) => {
    await expect(canvas.getByRole("button", { name: /^Press (a new|the) key/ })).toHaveTextContent("Shift + M");
  },
};

export const Empty: Story = { args: { keys: "" } };

export const Disabled: Story = { args: { disabled: true } };

export const Waiting: Story = {
  play: async ({ canvas, userEvent }) => {
    const key = canvas.getByRole("button", { name: /^Press (a new|the) key/ });
    await userEvent.click(key);
    await expect(key).toHaveTextContent("Press the key…");
  },
};

export const PressingAKeyGivesIt: Story = {
  tags: ["!dev", "!autodocs"],
  play: async ({ args, canvas, userEvent }) => {
    const key = canvas.getByRole("button", { name: /^Press (a new|the) key/ });
    await userEvent.click(key);
    await userEvent.keyboard("{Control>}[KeyK]{/Control}");
    await expect(mocked(args.onKeys).mock.calls).toEqual([["ctrl+k"]]);
    // It shows what it is told: it changes nothing by itself.
    await expect(key).toHaveTextContent("Shift + M");
  },
};

export const AKeyWithoutAName: Story = {
  name: "Unknown key",
  play: async ({ args, canvas, userEvent }) => {
    await userEvent.click(canvas.getByRole("button", { name: /^Press (a new|the) key/ }));
    await userEvent.keyboard("[Lang1]");
    await expect(canvas.getByRole("status")).toHaveTextContent("That key cannot be used.");
    await expect(mocked(args.onKeys)).not.toHaveBeenCalled();
  },
};

export const AltGrCombined: Story = {
  name: "AltGr combined",
  play: async ({ args, canvas, canvasElement, userEvent }) => {
    const key = canvas.getByRole("button", { name: /^Press (a new|the) key/ });
    await userEvent.click(key);
    const down = new KeyboardEvent("keydown", { code: "KeyE", key: "€", modifierAltGraph: true, ctrlKey: true, altKey: true, bubbles: true, cancelable: true });
    canvasElement.querySelector(".key-field__key")?.dispatchEvent(down);
    await expect(await canvas.findByRole("status")).toHaveTextContent("Plinth does not combine AltGr with another key.");
    await userEvent.click(canvas.getByRole("button", { name: "Use Ctrl + Alt + E" }));
    await expect(mocked(args.onKeys).mock.calls).toEqual([["ctrl+alt+e"]]);
  },
};
