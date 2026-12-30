import type { Meta, StoryObj } from "@storybook/react-vite";
import { expect } from "storybook/test";

import type { ContrastFailure } from "../../adapters/panelApi";
import { NO_LOOK } from "../../look";
import { LookWarnings } from "./LookWarnings";

const failure = (foreground: string, background: string, ratio: number, required: number): ContrastFailure => ({
  component: null,
  tone: null,
  foreground: `color.button.${foreground}`,
  background: `color.${background}`,
  ratio,
  required,
});

const meta = {
  title: "Components/LookWarnings",
  component: LookWarnings,
  parameters: { window: "settings" },
  args: { look: NO_LOOK, failures: [] },
  render: (args) => (
    <main className="settings-window">
      <LookWarnings {...args} />
    </main>
  ),
} satisfies Meta<typeof LookWarnings>;

export default meta;
type Story = StoryObj<typeof meta>;

/** Each thing once, by its worst, and never rounded up to enough. */
export const FourThings: Story = {
  args: {
    failures: [
      failure("text.rest", "button.background.rest", 3.1, 4.5),
      failure("text.rest", "button.background.pressed", 2.1, 4.5),
      failure("secondary.text.rest", "button.background.rest", 4.49, 4.5),
      failure("icon.rest", "button.background.rest", 1, 3),
      failure("border", "panel.background", 2.99, 3),
    ],
  },
  play: async ({ canvas }) => {
    const all = [...canvas.getByRole("status").children].map((one) => one.textContent);
    await expect(all).toEqual([
      "The name is hard to read: a contrast of 2.1, and it takes 4.5.",
      "The second text is hard to read: a contrast of 4.4, and it takes 4.5.",
      "The icon is hard to see: a contrast of 1, and it takes 3.",
      "The border is hard to see on the panel: a contrast of 2.9, and it takes 3.",
    ]);
  },
};

export const OverAnImage: Story = {
  args: { look: { ...NO_LOOK, image: { kind: "file", path: "images/a.png" } } },
  play: async ({ canvas }) => {
    await expect(canvas.getByRole("status")).toHaveTextContent("Over an image Plinth cannot measure whether something can be read.");
  },
};

export const ABlankKey: Story = {
  args: { look: { ...NO_LOOK, hideLabel: true } },
  play: async ({ canvas }) => {
    await expect(canvas.getByRole("status")).toHaveTextContent("The key will be blank: its name is hidden, and it has no icon or image.");
  },
};
