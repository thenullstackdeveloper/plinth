import type { Meta, StoryObj } from "@storybook/react-vite";
import { useState } from "react";
import { expect, fn, mocked, within } from "storybook/test";

import { DEFAULT_EDITOR } from "../../../e2e/fakeBackend";
import { FolderCard, type FolderCardProps } from "./FolderCard";

const [RAID] = DEFAULT_EDITOR.template.folders;

/** The card with the name as it is written and what is chosen, as the draft keeps them. */
function Kept(props: FolderCardProps) {
  const [folder, setFolder] = useState(props.folder);
  return (
    <FolderCard
      {...props}
      folder={folder}
      onRename={(name) => {
        setFolder({ ...folder, name: name === "" ? null : name });
        props.onRename(name);
      }}
      onAfterPress={(afterPress) => {
        setFolder({ ...folder, afterPress });
        props.onAfterPress(afterPress);
      }}
    />
  );
}

const meta = {
  title: "Components/FolderCard",
  component: FolderCard,
  parameters: { window: "settings" },
  args: { folder: RAID, readOnly: false, onRename: fn(), onAfterPress: fn(), onRemove: fn() },
  render: (args) => (
    <main className="settings-window">
      <Kept {...args} />
    </main>
  ),
} satisfies Meta<typeof FolderCard>;

export default meta;
type Story = StoryObj<typeof meta>;

const CHOICES = ["It closes", "Goes back to the start", "Stays open"];

/** One that says nothing of what it does closes. */
export const ItCloses: Story = {
  play: async ({ canvas }) => {
    await expect(await canvas.findByRole("textbox", { name: "Name of the folder" })).toHaveValue("Raid");
    const group = within(canvas.getByRole("group", { name: "After one of its buttons is touched" }));
    const pressed = group.getAllByRole("button").map((one) => [one.textContent, one.getAttribute("aria-pressed")]);
    await expect(pressed).toEqual(CHOICES.map((name, at) => [name, String(at === 0)]));
    await expect(canvas.getByRole("button", { name: "Delete the folder" })).toBeEnabled();
  },
};

/** Its id is of no use to people, and is not said. */
export const WithoutAName: Story = {
  args: { folder: { ...RAID, id: "folder_1", name: null, afterPress: "stay" } },
  play: async ({ canvas, canvasElement }) => {
    await expect(await canvas.findByRole("textbox", { name: "Name of the folder" })).toHaveValue("");
    await expect(canvas.getByRole("button", { name: "Stays open" })).toHaveAttribute("aria-pressed", "true");
    await expect(canvasElement).not.toHaveTextContent("folder_1");
  },
};

export const ReadOnly: Story = {
  args: { readOnly: true },
  play: async ({ canvas }) => {
    await expect(await canvas.findByRole("textbox", { name: "Name of the folder" })).toBeDisabled();
    for (const button of canvas.getAllByRole("button")) await expect(button).toBeDisabled();
  },
};

export const EachThingCallsItsOwn: Story = {
  tags: ["!dev", "!autodocs"],
  args: { folder: { ...RAID, name: null } },
  play: async ({ args, canvas, userEvent }) => {
    const field = await canvas.findByRole("textbox", { name: "Name of the folder" });
    // Each of these is two units of the text of the browser.
    await userEvent.type(field, "🗡".repeat(24));
    await expect(mocked(args.onRename).mock.lastCall).toEqual(["🗡".repeat(24)]);
    await userEvent.type(field, "🗡");
    await expect(field).toHaveValue("🗡".repeat(24));
    for (const name of ["Goes back to the start", "Stays open", "It closes"]) await userEvent.click(canvas.getByRole("button", { name }));
    await expect(mocked(args.onAfterPress).mock.calls).toEqual([["home"], ["stay"], ["close"]]);
    await userEvent.click(canvas.getByRole("button", { name: "Delete the folder" }));
    await expect(mocked(args.onRemove)).toHaveBeenCalledOnce();
  },
};
