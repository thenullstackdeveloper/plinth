import type { Meta, StoryObj } from "@storybook/react-vite";
import { expect, fn, mocked } from "storybook/test";

import { DEFAULT_EDITOR } from "../../../e2e/fakeBackend";
import { GestureTabs } from "./GestureTabs";

const { template } = DEFAULT_EDITOR;
const HEAL = template.buttons.find(({ id }) => id === "heal")!;

const meta = {
  title: "Components/GestureTabs",
  component: GestureTabs,
  parameters: { window: "settings" },
  args: { template, button: HEAL, gesture: "tap", onGesture: fn(), children: <p>What it does</p> },
  render: (args) => (
    <main className="settings-window">
      <GestureTabs {...args} />
    </main>
  ),
} satisfies Meta<typeof GestureTabs>;

export default meta;
type Story = StoryObj<typeof meta>;

export const Tap: Story = {
  play: async ({ args, canvas, userEvent }) => {
    await expect(canvas.getAllByRole("tab").map((tab) => tab.textContent)).toEqual([
      "Tap Shift + 7",
      "Long press Shift + 8",
      "Double tap Nothing",
    ]);
    await userEvent.click(canvas.getByRole("tab", { name: /^Double tap/ }));
    await expect(mocked(args.onGesture).mock.calls).toEqual([["doubleTap"]]);
  },
};

export const WithoutATap: Story = {
  args: { button: { ...HEAL, tap: null, longPress: null }, gesture: "longPress" },
  play: async ({ canvas }) => {
    await expect(canvas.getByRole("tabpanel")).toHaveTextContent("First choose what the tap does.");
  },
};
