import type { Meta, StoryObj } from "@storybook/react-vite";
import { expect, fireEvent, fn, mocked } from "storybook/test";

import { ColourField } from "./ColourField";

const meta = {
  title: "Components/ColourField",
  component: ColourField,
  parameters: { window: "settings" },
  args: {
    token: "color.button.border",
    colour: "#33669980",
    isOwn: true,
    takesOpacity: true,
    onColour: fn(),
    onBack: fn(),
    onClose: fn(),
  },
  render: (args) => (
    <main className="settings-window">
      <ColourField {...args} />
    </main>
  ),
} satisfies Meta<typeof ColourField>;

export default meta;
type Story = StoryObj<typeof meta>;

/** What was given last, without the change it goes on with. */
const last = (onColour: (colour: string, join?: string) => void) => mocked(onColour).mock.lastCall?.[0];

/** The code is the colour alone, and how much is seen of what is under it goes apart. */
export const Translucent: Story = {
  play: async ({ canvas }) => {
    await expect(await canvas.findByRole("dialog", { name: "Border" })).toBeVisible();
    await expect(canvas.getByLabelText("Colour")).toHaveValue("#336699");
    await expect(canvas.getByRole("textbox", { name: "Code" })).toHaveValue("#336699");
    await expect(canvas.getByRole("spinbutton", { name: "Opacity" })).toHaveValue(50);
    await expect(canvas.getByRole("button", { name: "Back to the tone’s" })).toBeEnabled();
  },
};

export const WithoutOpacity: Story = {
  args: { token: "color.button.text.rest", colour: "#e6e8f0", takesOpacity: false },
  play: async ({ canvas }) => {
    await expect(await canvas.findByRole("dialog", { name: "Text" })).toBeVisible();
    await expect(canvas.queryByRole("spinbutton")).toBeNull();
  },
};

export const OfTheTone: Story = {
  args: { isOwn: false },
  play: async ({ canvas }) => {
    await expect(await canvas.findByRole("button", { name: "Back to the tone’s" })).toBeDisabled();
  },
};

/** The eight figures are only of a colour that is not opaque, and all in small letters. */
export const TheColourKeepsItsOpacity: Story = {
  tags: ["!dev", "!autodocs"],
  play: async ({ args, canvas }) => {
    const colour = await canvas.findByLabelText("Colour");
    fireEvent.input(colour, { target: { value: "#aabbcc" } });
    await expect(last(args.onColour)).toBe("#aabbcc80");
    const opacity = canvas.getByRole("spinbutton", { name: "Opacity" });
    for (const [many, wanted] of [
      ["0", "#33669900"],
      ["1", "#33669903"],
      ["99", "#336699fc"],
      ["100", "#336699"],
    ]) {
      fireEvent.change(opacity, { target: { value: many } });
      fireEvent.blur(opacity);
      await expect(last(args.onColour)).toBe(wanted);
    }
    const code = canvas.getByRole("textbox", { name: "Code" });
    fireEvent.change(code, { target: { value: "#AABBCC" } });
    fireEvent.blur(code);
    await expect(last(args.onColour)).toBe("#aabbcc80");
  },
};

export const ItGoesBackAndCloses: Story = {
  tags: ["!dev", "!autodocs"],
  play: async ({ args, canvas, userEvent }) => {
    await userEvent.click(await canvas.findByRole("button", { name: "Back to the tone’s" }));
    await expect(mocked(args.onBack).mock.calls).toHaveLength(1);
    await expect(mocked(args.onColour).mock.calls).toEqual([]);
    await userEvent.click(canvas.getByRole("button", { name: "Close" }));
    await expect(mocked(args.onClose).mock.calls).toHaveLength(1);
  },
};
