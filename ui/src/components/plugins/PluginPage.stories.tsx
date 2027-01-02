import type { Meta, StoryObj } from "@storybook/react-vite";
import { expect, fn, mocked } from "storybook/test";

import type { PluginDto } from "../../adapters/panelApi";
import plugins from "../../testing/fixtures/plugins.json";
import { PluginPage } from "./PluginPage";

const METER = plugins.asItComes.en as PluginDto;

const meta = {
  title: "Components/PluginPage",
  component: PluginPage,
  parameters: { window: "settings" },
  args: { plugin: METER, onTurn: fn(), onChange: fn() },
  render: (args) => (
    <main className="settings-window">
      <PluginPage {...args} />
    </main>
  ),
} satisfies Meta<typeof PluginPage>;

export default meta;
type Story = StoryObj<typeof meta>;

export const On: Story = {
  args: { plugin: { ...METER, usedBy: [{ title: "Night Shift", buttons: 2 }, { title: "Mist", buttons: 1 }] } },
  play: async ({ args, canvas, userEvent }) => {
    await expect(canvas.getByText("By Plinth · 1.0.0")).toBeVisible();
    await expect(canvas.getByText("Used by: Night Shift (2 keys), Mist (1 key).")).toBeVisible();
    // It says what it turns on.
    await userEvent.click(canvas.getByRole("checkbox", { name: "Performance Meter" }));
    await expect(mocked(args.onTurn).mock.calls).toEqual([[false]]);
  },
};

export const NoSettings: Story = {
  name: "Without settings",
  args: { plugin: { ...METER, builtIn: false, on: false, settings: [] } },
  play: async ({ canvas }) => {
    await expect(canvas.getByText("1.0.0")).toBeVisible();
    await expect(canvas.queryByRole("group")).toBeNull();
    await expect(canvas.getByText("No template uses it.")).toBeVisible();
  },
};

const UNREAD = "plugins.json cannot be read: The process cannot access the file because it is being used by another process. (os error 32)";

/** What it says below is not what was chosen of it: that could not be read as Plinth started, and it says why. */
export const Unread: Story = {
  args: { plugin: { ...METER, unread: UNREAD } },
  play: async ({ canvas }) => {
    await expect(canvas.getByText(UNREAD, { exact: false })).toBeVisible();
    await expect(canvas.getAllByRole("spinbutton")).toHaveLength(4);
  },
};

/** Each stops next to the other, and says so to who does not see the buttons. */
export const Limits: Story = {
  tags: ["!dev", "!autodocs"],
  play: async ({ canvas }) => {
    const said = canvas.getAllByRole("spinbutton").map((field) => ["aria-valuemin", "aria-valuemax"].map((limit) => field.getAttribute(limit)));
    await expect(said).toEqual([["10", "79"], ["71", "100"], ["10", "94"], ["86", "100"]]);
  },
};
