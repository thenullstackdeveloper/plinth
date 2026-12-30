import type { Meta, StoryObj } from "@storybook/react-vite";
import { expect, fn, mocked } from "storybook/test";

import { DEFAULT_EDITOR } from "../../../e2e/fakeBackend";
import type { EditAction, EditButton } from "../../adapters/panelApi";
import { ActionPicker } from "./ActionPicker";

const { template, launchers } = DEFAULT_EDITOR;
const [MAP] = template.buttons;
const doing = (tap: EditAction | null): EditButton => ({ ...MAP, tap });

const meta = {
  title: "Components/ActionPicker",
  component: ActionPicker,
  parameters: { window: "settings" },
  args: { template, launchers, button: MAP, gesture: "tap", onChange: fn() },
  render: (args) => (
    <main className="settings-window">
      <ActionPicker {...args} />
    </main>
  ),
} satisfies Meta<typeof ActionPicker>;

export default meta;
type Story = StoryObj<typeof meta>;

export const AKey: Story = {};

export const AnApplication: Story = {
  args: { button: doing({ kind: "app", action: "app.launch:discord" }) },
  play: async ({ args, canvas, userEvent }) => {
    const list = canvas.getByRole("combobox", { name: "Application" });
    await expect(list).toHaveDisplayValue("Discord");
    await userEvent.selectOptions(list, "Razer Synapse (not on this computer, or hidden)");
    await expect(mocked(args.onChange).mock.calls).toEqual([[{ kind: "app", action: "app.launch:razer" }]]);
  },
};

export const AskingAKey: Story = {
  args: { button: doing({ kind: "app", action: "app.back" }) },
  play: async ({ args, canvas, userEvent }) => {
    await userEvent.click(canvas.getByRole("button", { name: "Key" }));
    await expect(args.onChange, "until there is one").not.toHaveBeenCalled();
    await userEvent.click(canvas.getByRole("button", { name: /Press to choose/ }));
    await userEvent.keyboard("[KeyH]");
    await expect(mocked(args.onChange).mock.calls).toEqual([[{ kind: "keys", keys: ["h"] }]]);
  },
};

export const NoApplications: Story = {
  args: { launchers: [] },
  play: async ({ canvas }) => {
    await expect(canvas.getByText("Plinth knows no application to open.")).toBeVisible();
  },
};

export const Unknown: Story = {
  args: { button: doing({ kind: "other", action: "game.jump" }) },
  play: async ({ canvas }) => {
    await expect(canvas.getByText("game.jump")).toBeVisible();
    await expect(canvas.queryByRole("button", { pressed: true })).toBeNull();
  },
};
