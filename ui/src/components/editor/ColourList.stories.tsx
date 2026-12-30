import type { Meta, StoryObj } from "@storybook/react-vite";
import { expect, fn, mocked } from "storybook/test";

import defaultTheme from "../../testing/fixtures/themes/default.json";
import { ColourList } from "./ColourList";

const BORDER = "color.button.border";
const HALO = "color.button.halo.rest";

const meta = {
  title: "Components/ColourList",
  component: ColourList,
  parameters: { window: "settings" },
  args: { vars: defaultTheme.vars, own: {}, onColour: fn(), onAllBack: fn(), onOpen: fn() },
  render: (args) => (
    <main className="settings-window">
      <ColourList {...args} />
    </main>
  ),
} satisfies Meta<typeof ColourList>;

export default meta;
type Story = StoryObj<typeof meta>;

export const OfTheTone: Story = {
  play: async ({ canvas }) => {
    await expect(await canvas.findByRole("button", { name: "Back to the tone’s" })).toBeDisabled();
    await expect(canvas.queryByText("A dot marks those you changed")).toBeNull();
  },
};

export const SomeChanged: Story = {
  args: { own: { [BORDER]: "#33669980", "color.button.text.rest": "#e0b05c" } },
  play: async ({ canvas }) => {
    await expect(canvas.getByText("A dot marks those you changed")).toBeVisible();
    // The dot is said too.
    await expect(await canvas.findByRole("button", { name: "Border" })).toHaveAccessibleDescription("A dot marks those you changed");
    await expect(canvas.getByRole("button", { name: "Background" })).not.toHaveAccessibleDescription();
  },
};

export const ReadOnly: Story = {
  args: { own: { [BORDER]: "#33669980" }, disabled: true },
  play: async ({ canvas }) => {
    for (const one of await canvas.findAllByRole("button")) await expect(one).toBeDisabled();
  },
};

/** Until Rust says them, only those of the button are known. */
export const NotKnownYet: Story = {
  args: { vars: undefined, own: { [BORDER]: "#33669980" } },
  play: async ({ canvas }) => {
    await expect(await canvas.findByRole("button", { name: "Border" })).toBeEnabled();
    await expect(canvas.getByRole("button", { name: "Background" })).toBeDisabled();
  },
};

/** A halo is not seen in most templates: once it is chosen, it is. */
export const OneThatWasNotSeenComesInSight: Story = {
  tags: ["!dev", "!autodocs"],
  play: async ({ args, canvas, userEvent }) => {
    await userEvent.click(await canvas.findByRole("button", { name: "Halo" }));
    await expect(mocked(args.onOpen!).mock.lastCall).toEqual([HALO]);
    const code = canvas.getByRole("textbox", { name: "Code" });
    await userEvent.clear(code);
    await userEvent.type(code, "AABBCC");
    await expect(mocked(args.onColour).mock.calls).toEqual([[HALO, "#aabbcc", `${HALO}/code`]]);
    await userEvent.click(canvas.getByRole("button", { name: "Close" }));
    await expect(mocked(args.onOpen!).mock.lastCall).toEqual([null]);
  },
};

export const AllGoBackAndTheFocusStays: Story = {
  tags: ["!dev", "!autodocs"],
  args: { own: { [BORDER]: "#33669980" } },
  play: async ({ args, canvas, userEvent }) => {
    await userEvent.click(await canvas.findByRole("button", { name: "Back to the tone’s" }));
    await expect(mocked(args.onAllBack).mock.calls).toHaveLength(1);
    await expect(canvas.getByRole("button", { name: "Background" })).toHaveFocus();
  },
};
