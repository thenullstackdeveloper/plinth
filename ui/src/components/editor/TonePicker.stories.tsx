import type { Meta, StoryObj } from "@storybook/react-vite";
import { expect, fn, mocked } from "storybook/test";

import defaultTheme from "../../testing/fixtures/themes/default.json";
import { TonePicker } from "./TonePicker";

const meta = {
  title: "Components/TonePicker",
  component: TonePicker,
  parameters: { window: "settings" },
  args: { tones: defaultTheme.tones, chosen: null, onPick: fn() },
  render: (args) => (
    <main className="settings-window">
      <TonePicker {...args} />
    </main>
  ),
} satisfies Meta<typeof TonePicker>;

export default meta;
type Story = StoryObj<typeof meta>;

/** None and the twelve, by their names. */
const NAMES = [
  "The template’s",
  "Accent",
  "Danger",
  "Warning",
  "Success",
  "Info",
  "Subtle",
  "Group 1",
  "Group 2",
  "Group 3",
  "Group 4",
  "Group 5",
  "Group 6",
];

/** Each says what it is without its colour: to a reader, and to who points at it. */
export const TheTemplates: Story = {
  play: async ({ canvas }) => {
    const all = await canvas.findAllByRole("button");
    await expect(all.map((one) => one.getAttribute("aria-label") ?? one.textContent)).toEqual(NAMES);
    await expect(all.map((one) => one.title)).toEqual(NAMES);
    await expect(all.map((one) => one.getAttribute("aria-pressed"))).toEqual(NAMES.map((_, at) => String(at === 0)));
  },
};

export const OneChosen: Story = {
  args: { chosen: "muted" },
  play: async ({ canvas }) => {
    await expect(await canvas.findByRole("button", { name: "Subtle" })).toHaveAttribute("aria-pressed", "true");
    await expect(canvas.getByRole("button", { name: "The template’s" })).toHaveAttribute("aria-pressed", "false");
  },
};

export const ReadOnly: Story = {
  args: { chosen: "info", disabled: true },
  play: async ({ canvas }) => {
    const all = await canvas.findAllByRole("button");
    for (const one of all) await expect(one).toBeDisabled();
  },
};

export const PickingOneGivesItsName: Story = {
  tags: ["!dev", "!autodocs"],
  args: { chosen: "info" },
  play: async ({ args, canvas, userEvent }) => {
    await userEvent.click(await canvas.findByRole("button", { name: "Group 3" }));
    await userEvent.click(canvas.getByRole("button", { name: "Subtle" }));
    await userEvent.click(canvas.getByRole("button", { name: "The template’s" }));
    await expect(mocked(args.onPick).mock.calls).toEqual([["group-3"], ["muted"], [null]]);
  },
};
