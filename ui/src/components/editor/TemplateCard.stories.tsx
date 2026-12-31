import type { Meta, StoryObj } from "@storybook/react-vite";
import { expect, fn, mocked } from "storybook/test";

import { DEFAULT_EDITOR } from "../../../e2e/fakeBackend";
import { TemplateCard } from "./TemplateCard";

const { themes } = DEFAULT_EDITOR;

const meta = {
  title: "Components/TemplateCard",
  component: TemplateCard,
  parameters: { window: "settings" },
  args: { theme: { base: null, own: 0 }, themes, readOnly: false, onTheme: fn(), onDropOwn: fn() },
  render: (args) => (
    <main className="settings-window">
      <TemplateCard {...args} />
    </main>
  ),
} satisfies Meta<typeof TemplateCard>;

export default meta;
type Story = StoryObj<typeof meta>;

/** One that writes no theme is on Plinth's own, and nothing is said of values it does not have. */
export const WithoutATheme: Story = {
  play: async ({ canvas }) => {
    await expect((await canvas.findAllByRole("radio"))[0]).toBeChecked();
    await expect(canvas.queryByRole("button", { name: "Remove them" })).toBeNull();
    await expect(canvas.queryByText(/of its own/)).toBeNull();
  },
};

/** How many there are is said, and that they stay. */
export const WithItsOwnValues: Story = {
  name: "With own values",
  args: { theme: { base: "arte", own: 18 } },
  play: async ({ canvas }) => {
    await expect(await canvas.findByRole("radio", { name: "Art" })).toBeChecked();
    await expect(canvas.getByText(/\b18 colours and sizes\b.*\bstay\b/)).toBeVisible();
    await expect(canvas.getByRole("button", { name: "Remove them" })).toBeEnabled();
  },
};

export const WithOneValue: Story = {
  args: { theme: { base: null, own: 1 } },
  play: async ({ canvas }) => {
    await expect(await canvas.findByText(/\b1 colour or size\b/)).toBeVisible();
  },
};

export const ReadOnly: Story = {
  args: { theme: { base: "arte", own: 3 }, readOnly: true },
  play: async ({ canvas }) => {
    for (const one of await canvas.findAllByRole("radio")) await expect(one).toBeDisabled();
    await expect(canvas.getByText(/\b3 colours and sizes\b/)).toBeVisible();
    await expect(canvas.getByRole("button", { name: "Remove them" })).toBeDisabled();
  },
};

export const EachThingCallsItsOwn: Story = {
  tags: ["!dev", "!autodocs"],
  args: { theme: { base: "arte", own: 3 } },
  play: async ({ args, canvas, userEvent }) => {
    await userEvent.click(await canvas.findByRole("radio", { name: "Neon" }));
    await userEvent.click(canvas.getByRole("button", { name: "Remove them" }));
    await expect(mocked(args.onTheme).mock.calls).toEqual([["neon"]]);
    await expect(mocked(args.onDropOwn)).toHaveBeenCalledOnce();
  },
};
