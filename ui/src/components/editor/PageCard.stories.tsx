import type { Meta, StoryObj } from "@storybook/react-vite";
import { useState } from "react";
import { expect, fn, mocked } from "storybook/test";

import { DEFAULT_EDITOR } from "../../../e2e/fakeBackend";
import { PageCard, type PageCardProps } from "./PageCard";

const [, COMBAT] = DEFAULT_EDITOR.template.pages;

/** The card with the name as it is written, as the draft keeps it. */
function Kept(props: PageCardProps) {
  const [name, setName] = useState(props.page.name);
  return (
    <PageCard
      {...props}
      page={{ ...props.page, name }}
      onRename={(next) => {
        setName(next === "" ? null : next);
        props.onRename(next);
      }}
    />
  );
}

const meta = {
  title: "Components/PageCard",
  component: PageCard,
  parameters: { window: "settings" },
  args: { page: COMBAT, readOnly: false, onRename: fn(), onRemove: fn() },
  render: (args) => (
    <main className="settings-window">
      <Kept {...args} />
    </main>
  ),
} satisfies Meta<typeof PageCard>;

export default meta;
type Story = StoryObj<typeof meta>;

export const WithAName: Story = {
  play: async ({ canvas }) => {
    await expect(await canvas.findByRole("textbox", { name: "Name of the page" })).toHaveValue("Combat");
    await expect(canvas.getByRole("button", { name: "Delete the page" })).toBeEnabled();
  },
};

/** What is seen of it then is its number. */
export const WithoutAName: Story = {
  args: { page: { ...COMBAT, name: null } },
  play: async ({ canvas }) => {
    const field = await canvas.findByRole("textbox", { name: "Name of the page" });
    await expect(field).toHaveValue("");
    await expect(field).toHaveAttribute("placeholder", expect.stringMatching(/number/));
  },
};

export const ReadOnly: Story = {
  args: { readOnly: true },
  play: async ({ canvas }) => {
    await expect(await canvas.findByRole("textbox", { name: "Name of the page" })).toBeDisabled();
    await expect(canvas.getByRole("button", { name: "Delete the page" })).toBeDisabled();
  },
};

export const TwentyFourLettersAtMost: Story = {
  tags: ["!dev", "!autodocs"],
  args: { page: { ...COMBAT, name: "" } },
  play: async ({ args, canvas, userEvent }) => {
    const field = await canvas.findByRole("textbox", { name: "Name of the page" });
    // Each of these is two units of the text of the browser.
    await userEvent.type(field, "🗡".repeat(24));
    await expect(mocked(args.onRename).mock.lastCall).toEqual(["🗡".repeat(24)]);
    await userEvent.type(field, "🗡");
    await expect(field).toHaveValue("🗡".repeat(24));
    await userEvent.click(canvas.getByRole("button", { name: "Delete the page" }));
    await expect(mocked(args.onRemove)).toHaveBeenCalledOnce();
  },
};
