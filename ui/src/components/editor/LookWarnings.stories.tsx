import type { Meta, StoryObj } from "@storybook/react-vite";
import { expect } from "storybook/test";

import type { ContrastFailure } from "../../adapters/panelApi";
import { NO_LOOK } from "../../look";
import { saidBadly, sentencesIn } from "../../testing/readsBadly";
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

// Each thing had a sentence, and they did not fit: now all of them are in one. What is said of each is the same.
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
    const said = canvas.getByRole("status").textContent;
    await expect(saidBadly(said)).toEqual([
      ["name", 2.1, 4.5],
      ["second text", 4.4, 4.5],
      ["icon", 1, 3],
      ["border", 2.9, 3],
    ]);
    await expect(sentencesIn(said)).toBe(1);
  },
};

export const OverAnImage: Story = {
  args: { look: { ...NO_LOOK, image: { kind: "file", path: "images/a.png" } } },
  play: async ({ canvas }) => {
    await expect(canvas.getByRole("status")).toHaveTextContent("Over an image Plinth cannot measure whether something can be read.");
  },
};

/** What reads badly is measured against the colours: that the picture behind is not is said with it, and at no other time. */
export const OverABackground: Story = {
  args: { isOverBackground: true, failures: [failure("text.rest", "button.background.rest", 3.1, 4.5)] },
  play: async ({ canvas }) => {
    await expect(canvas.getByRole("status")).toHaveTextContent(/3\.1.*The background is not measured\.$/);
  },
};

export const BackgroundAlone: Story = {
  args: { isOverBackground: true },
  play: async ({ canvas }) => {
    await expect(canvas.getByRole("status")).toBeEmptyDOMElement();
  },
};

export const ABlankKey: Story = {
  args: { look: { ...NO_LOOK, hideLabel: true } },
  play: async ({ canvas }) => {
    await expect(canvas.getByRole("status")).toHaveTextContent("The key will be blank: its name is hidden, and it has no icon or image.");
  },
};

/** All that can be said of a button, in the order it is said. */
export const OverAPictureBehindTheSidebar: Story = {
  name: "Behind the sidebar",
  args: {
    look: { ...NO_LOOK, hideLabel: true, image: { kind: "file", path: "images/a.png" } },
    failures: [failure("text.rest", "button.background.rest", 2, 4.5)],
    overPanelImage: true,
  },
  play: async ({ canvas }) => {
    const said = canvas.getByRole("status").textContent ?? "";
    const parts = ["4.5", "Over an image Plinth cannot measure", "There is an image behind the sidebar: Plinth cannot measure whether the button stands out on it."];
    await expect(parts.map((part) => said.indexOf(part)).every((at, n, all) => at >= 0 && (n === 0 || at > all[n - 1]))).toBe(true);
  },
};
