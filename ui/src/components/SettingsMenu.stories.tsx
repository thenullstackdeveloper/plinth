import type { Meta, StoryObj } from "@storybook/react-vite";
import { expect, fn, mocked } from "storybook/test";

import { SettingsMenu } from "./SettingsMenu";

const meta = {
  title: "Views/SettingsMenu",
  component: SettingsMenu,
  parameters: { window: "settings" },
  args: { section: "panel", onPick: fn() },
  // Alone in its window, whose colours and letters it takes.
  render: (args) => (
    <main className="settings-window">
      <SettingsMenu {...args} />
    </main>
  ),
} satisfies Meta<typeof SettingsMenu>;

export default meta;
type Story = StoryObj<typeof meta>;

export const OnThePanel: Story = {
  name: "Panel",
  play: async ({ canvas }) => {
    await expect(canvas.getByRole("navigation", { name: "Sections" })).toBeVisible();
    const entries = canvas.getAllByRole("button");
    // The templates have their section between the panel and the buttons now.
    await expect(entries.map((entry) => entry.textContent)).toEqual(["Panel", "Templates", "Buttons", "Applications", "Plugins"]);
    await expect(entries.map((entry) => entry.getAttribute("aria-current"))).toEqual(["page", null, null, null, null]);
  },
};

export const OnTheApplications: Story = {
  name: "Applications",
  args: { section: "applications" },
  play: async ({ canvas }) => {
    const entries = canvas.getAllByRole("button");
    // The templates have their section between the panel and the buttons now.
    await expect(entries.map((entry) => entry.textContent)).toEqual(["Panel", "Templates", "Buttons", "Applications", "Plugins"]);
    await expect(entries.map((entry) => entry.getAttribute("aria-current"))).toEqual([null, null, null, "page", null]);
  },
};

export const WithoutApplications: Story = {
  args: { without: ["applications"] },
  play: async ({ canvas }) => {
    const entries = canvas.getAllByRole("button");
    // The templates have their section between the panel and the buttons now.
    await expect(entries.map((entry) => entry.textContent)).toEqual(["Panel", "Templates", "Buttons", "Plugins"]);
  },
};

export const PickingASectionCallsOnPick: Story = {
  tags: ["!dev", "!autodocs"],
  play: async ({ args, canvas, userEvent }) => {
    await userEvent.click(canvas.getByRole("button", { name: "Applications" }));
    await expect(mocked(args.onPick).mock.calls).toEqual([["applications"]]);
    // What is shown is what it is told: it changes nothing by itself.
    await expect(canvas.getByRole("button", { name: "Panel" })).toHaveAttribute("aria-current", "page");
  },
};

export const PickingThePanelCallsOnPick: Story = {
  tags: ["!dev", "!autodocs"],
  args: { section: "applications" },
  play: async ({ args, canvas, userEvent }) => {
    await userEvent.click(canvas.getByRole("button", { name: "Panel" }));
    await expect(mocked(args.onPick).mock.calls).toEqual([["panel"]]);
  },
};
