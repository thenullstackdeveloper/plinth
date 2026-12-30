import type { Meta, StoryObj } from "@storybook/react-vite";
import { expect, fn, mocked } from "storybook/test";

import { DEFAULT_EDITOR } from "../../../e2e/fakeBackend";
import { NO_LOOK } from "../../look";
import { LookPanel } from "./LookPanel";

const { template, images } = DEFAULT_EDITOR;
const [MAP] = template.buttons;

const meta = {
  title: "Components/LookPanel",
  component: LookPanel,
  parameters: { window: "settings" },
  args: { button: MAP, images, readOnly: false, onChange: fn(), onPicture: fn() },
  render: (args) => (
    <main className="settings-window">
      <LookPanel {...args} />
    </main>
  ),
} satisfies Meta<typeof LookPanel>;

export default meta;
type Story = StoryObj<typeof meta>;

export const WithAnIcon: Story = {
  play: async ({ canvas, canvasElement }) => {
    await expect(canvas.getByRole("group", { name: "Icon" })).toHaveTextContent("lucide:map");
    await expect(canvasElement.querySelector(".look-panel__icon .editor-icon")).toBeVisible();
    await expect(canvas.getByRole("button", { name: "Remove the icon" })).toBeEnabled();
  },
};

export const WithoutAnIcon: Story = {
  args: { button: { ...MAP, look: NO_LOOK } },
  play: async ({ canvas }) => {
    await expect(canvas.getByRole("group", { name: "Icon" })).toHaveTextContent("No icon");
    await expect(canvas.getByRole("button", { name: "Remove the icon" })).toBeDisabled();
  },
};

export const ReadOnly: Story = {
  args: { readOnly: true },
  play: async ({ canvas }) => {
    // There was one, and now the image has its own.
    const choose = canvas.getAllByRole("button", { name: "Choose…" });
    await expect(choose).toHaveLength(2);
    for (const button of choose) await expect(button).toBeDisabled();
    await expect(canvas.getByRole("button", { name: "Remove the icon" })).toBeDisabled();
  },
};

/** The rest of the look stays: it is only read here. */
export const TakingTheIconAwayKeepsTheRest: Story = {
  tags: ["!dev", "!autodocs"],
  args: { button: { ...MAP, look: { ...MAP.look, tone: "info", sublabel: "Of the world" } } },
  play: async ({ args, canvas, userEvent }) => {
    await userEvent.click(canvas.getByRole("button", { name: "Remove the icon" }));
    const [[button]] = mocked(args.onChange).mock.calls;
    await expect(button).toEqual({ ...args.button, look: { ...args.button.look, icon: null } });
  },
};
