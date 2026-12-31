import type { Meta, StoryObj } from "@storybook/react-vite";
import { expect, fn, mocked } from "storybook/test";

import { named } from "../../testing/templates";
import { TemplateRow } from "./TemplateRow";

const PUT = /^Put\b.*\bon the panel\b/;
const EDIT = /^Edit\b/;
const DUPLICATE = /^Duplicate\b/;
const RENAME = /^Rename\b/;
const TITLE = /^Title\b/;
const GAME = /^Game\b/;

const meta = {
  title: "Components/TemplateRow",
  component: TemplateRow,
  parameters: { window: "settings" },
  args: {
    template: { ...named("raid/", "raid/"), game: "V Rising", applications: ["V Rising", "Discord"] },
    own: true,
    onPanel: false,
    panelOff: false,
    locked: false,
    renaming: false,
    onPut: fn(),
    onEdit: fn(),
    onDuplicate: fn(),
    onDelete: fn(),
    onRename: fn(),
  },
  render: (args) => (
    <main className="settings-window">
      <ul>
        <TemplateRow {...args} />
      </ul>
    </main>
  ),
} satisfies Meta<typeof TemplateRow>;

export default meta;
type Story = StoryObj<typeof meta>;

export const NotOnThePanel: Story = {
  name: "Another template",
  play: async ({ args, canvas, userEvent }) => {
    const row = canvas.getByRole("listitem");
    for (const said of ["raid/", "V Rising", "Discord"]) await expect(row).toHaveTextContent(said);
    await expect(row).not.toHaveTextContent("On the panel");
    // Only the one on the panel is edited.
    await expect(canvas.queryByRole("button", { name: EDIT })).toBeNull();

    await userEvent.click(canvas.getByRole("button", { name: PUT }));
    await userEvent.click(canvas.getByRole("button", { name: DUPLICATE }));
    await expect(mocked(args.onPut)).toHaveBeenCalledTimes(1);
    await expect(mocked(args.onDuplicate)).toHaveBeenCalledTimes(1);
    await expect(mocked(args.onEdit)).not.toHaveBeenCalled();
    // A button that is only an icon says what it does to who looks at it too.
    for (const button of canvas.getAllByRole("button")) {
      if (button.textContent?.trim() === "") await expect(button).toHaveAttribute("title");
    }
  },
};

export const OnThePanel: Story = {
  name: "On the panel",
  args: { onPanel: true, template: { ...named("builtin:desktop/", "Night Shift"), game: "Windows" }, own: false },
  play: async ({ args, canvas, userEvent }) => {
    await expect(canvas.getByRole("listitem")).toHaveTextContent("On the panel");
    await expect(canvas.queryByRole("button", { name: PUT })).toBeNull();
    // It is one of Plinth's.
    await expect(canvas.queryByRole("button", { name: RENAME })).toBeNull();
    await userEvent.click(canvas.getByRole("button", { name: EDIT }));
    await expect(mocked(args.onEdit)).toHaveBeenCalledTimes(1);
    await expect(mocked(args.onPut)).not.toHaveBeenCalled();
  },
};

/** Nothing is on a panel that is off this computer: this is the one it will have. */
export const ReadyForThePanel: Story = {
  name: "Panel off",
  args: { onPanel: true, panelOff: true },
  play: async ({ args, canvas, userEvent }) => {
    const row = canvas.getByRole("listitem");
    await expect(row).toHaveTextContent("Ready for the panel");
    await expect(row).not.toHaveTextContent("On the panel");
    await expect(canvas.queryByRole("button", { name: PUT })).toBeNull();
    await userEvent.click(canvas.getByRole("button", { name: EDIT }));
    await expect(mocked(args.onEdit)).toHaveBeenCalledTimes(1);
  },
};

export const DoesNotLoad: Story = {
  name: "Invalid template",
  args: {
    template: {
      ...named("broken.yaml", "broken (invalid)"),
      game: "Enshrouded",
      problem: { message: "components `a` and `b` share a cell on page main", original: null },
    },
  },
  play: async ({ canvas }) => {
    const row = canvas.getByRole("listitem");
    await expect(row).toHaveTextContent("broken (invalid)");
    await expect(row).toHaveTextContent("Enshrouded");
    await expect(row).toHaveTextContent("components a and b share a cell on page main");
    // As it is not copied: nothing is done with it until it is mended.
    await expect(canvas.getByRole("button", { name: RENAME })).toBeDisabled();
  },
};

export const Locked: Story = {
  name: "Locked panel",
  args: { locked: true },
  play: async ({ canvas }) => {
    await expect(canvas.getByRole("button", { name: PUT })).toBeDisabled();
    // A copy changes nothing on the panel.
    await expect(canvas.getByRole("button", { name: DUPLICATE })).toBeEnabled();
  },
};

export const Renaming: Story = {
  name: "Title and game",
  args: { template: { ...named("raid/", "Raid"), game: "V Rising" } },
  play: async ({ args, canvas, userEvent }) => {
    await expect(canvas.queryByRole("textbox")).toBeNull();
    await userEvent.click(canvas.getByRole("button", { name: RENAME }));
    const title = canvas.getByRole("textbox", { name: TITLE });
    await expect(title).toHaveValue("Raid");
    await expect(canvas.getByRole("textbox", { name: GAME })).toHaveValue("V Rising");
    await userEvent.clear(title);
    await userEvent.type(title, "霧の谷{Enter}");
    await expect(mocked(args.onRename).mock.calls).toEqual([["霧の谷", null]]);
  },
};

export const JustCopied: Story = {
  name: "Just copied",
  args: { renaming: true, template: { ...named("Raid 2/", "Raid 2"), game: "V Rising" } },
  play: async ({ args, canvas }) => {
    await expect(canvas.getByRole("textbox", { name: TITLE })).toHaveValue("Raid 2");
    await expect(canvas.getByRole("textbox", { name: TITLE })).toHaveFocus();
    await expect(mocked(args.onRename)).not.toHaveBeenCalled();
  },
};

export const TitleTooLong: Story = {
  name: "Title too long",
  args: { renaming: true, template: { ...named("raid/", "Raid"), game: "V Rising" } },
  play: async ({ args, canvas, userEvent }) => {
    const title = canvas.getByRole("textbox", { name: TITLE });
    const done = canvas.getByRole("button", { name: "Done" });
    await userEvent.clear(title);
    // Each one is two for the browser, and one for people.
    await userEvent.paste("🐺".repeat(40));
    await expect(done).toBeEnabled();
    await expect(canvas.queryByRole("status")).toBeNull();
    await userEvent.type(title, "a{Enter}");
    await expect(done).toBeDisabled();
    await expect(canvas.getByRole("status")).toBeVisible();
    await expect(title).toHaveAccessibleDescription("A title has 40 characters at most.");
    await expect(mocked(args.onRename)).not.toHaveBeenCalled();
  },
};

export const TitleLeft: Story = {
  name: "Title left",
  args: { template: named("raid/", "raid/") },
  play: async ({ args, canvas, userEvent }) => {
    // The mark of a folder is no part of a title.
    await userEvent.click(canvas.getByRole("button", { name: RENAME }));
    await expect(canvas.getByRole("textbox", { name: TITLE })).toHaveValue("raid");
    await userEvent.keyboard("Mist{Escape}");
    await expect(canvas.queryByRole("textbox")).toBeNull();
    await expect(canvas.getByRole("button", { name: RENAME })).toHaveFocus();

    await userEvent.click(canvas.getByRole("button", { name: RENAME }));
    await expect(canvas.getByRole("textbox", { name: TITLE })).toHaveValue("raid");
    await userEvent.keyboard("{Enter}");
    await expect(canvas.queryByRole("textbox")).toBeNull();
    await expect(mocked(args.onRename)).not.toHaveBeenCalled();
  },
};

export const LongFolder: Story = {
  name: "Only the game",
  args: { template: { ...named(`${"a".repeat(60)}/`, `${"a".repeat(60)}/`), game: "V Rising" } },
  play: async ({ args, canvas, userEvent }) => {
    // Its folder has a longer name than a title can be, and nobody touches it.
    await userEvent.click(canvas.getByRole("button", { name: RENAME }));
    const game = canvas.getByRole("textbox", { name: GAME });
    await userEvent.clear(game);
    await userEvent.type(game, "Palworld{Enter}");
    await expect(mocked(args.onRename).mock.calls).toEqual([[null, "Palworld"]]);
  },
};
