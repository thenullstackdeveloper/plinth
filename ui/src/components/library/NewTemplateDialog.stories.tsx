import type { Meta, StoryObj } from "@storybook/react-vite";
import { expect, fn, mocked, within } from "storybook/test";

import { named } from "../../testing/templates";
import { NewTemplateDialog } from "./NewTemplateDialog";

const TITLE = /^Title\b/;
const GAME = /^Game\b/;

const meta = {
  title: "Components/NewTemplateDialog",
  component: NewTemplateDialog,
  parameters: { window: "settings" },
  args: {
    templates: {
      builtin: [{ ...named("builtin:desktop/", "Night Shift"), game: "Windows" }],
      user: [{ ...named("raid/", "Raid"), game: "V Rising" }],
    },
    onCreate: fn(),
    onClose: fn(),
  },
  render: (args) => (
    <main className="settings-window">
      <NewTemplateDialog {...args} />
    </main>
  ),
} satisfies Meta<typeof NewTemplateDialog>;

export default meta;
type Story = StoryObj<typeof meta>;

/** What is sent is what `library.rs` is given in its tests: the title without spaces around it, and an empty game. */
export const Blank: Story = {
  play: async ({ args, canvas, userEvent }) => {
    await expect(canvas.getByRole("dialog", { name: "New template" })).toBeVisible();
    const title = canvas.getByRole("textbox", { name: TITLE });
    await expect(title).toHaveValue("");
    await expect(title).toHaveFocus();
    await expect(canvas.getByRole("textbox", { name: GAME })).toHaveValue("");
    // Blank, or any other: Plinth's and the user's.
    const from = canvas.getByRole("combobox", { name: "Start from" });
    await expect(from).toHaveDisplayValue("Blank");
    const options = within(from).getAllByRole("option");
    await expect(options.map((option) => option.textContent)).toEqual(["Blank", "Night Shift", "Raid"]);

    await userEvent.type(title, "  Late Shift  {Enter}");
    await expect(mocked(args.onCreate).mock.calls).toEqual([["Late Shift", "", null]]);
    await expect(mocked(args.onClose)).not.toHaveBeenCalled();
  },
};

export const FromAnother: Story = {
  name: "From another",
  play: async ({ args, canvas, userEvent }) => {
    const create = canvas.getByRole("button", { name: "Create" });
    const game = canvas.getByRole("textbox", { name: GAME });
    await userEvent.type(canvas.getByRole("textbox", { name: TITLE }), "Late Shift");
    await userEvent.selectOptions(canvas.getByRole("combobox", { name: "Start from" }), "Night Shift");
    // The game of the other one is its own until another is written, and spaces are none.
    await userEvent.click(create);
    await userEvent.type(game, "  ");
    await userEvent.click(create);
    await userEvent.type(game, "Palworld  ");
    await userEvent.selectOptions(canvas.getByRole("combobox", { name: "Start from" }), "Raid");
    await userEvent.click(create);
    await expect(mocked(args.onCreate).mock.calls).toEqual([
      ["Late Shift", "", "builtin:desktop/"],
      ["Late Shift", "", "builtin:desktop/"],
      ["Late Shift", "Palworld", "raid/"],
    ]);
  },
};

/** From one to forty letters, as Rust takes them: `a_new_one_has_from_one_to_forty_letters`. */
export const TitleTooLong: Story = {
  name: "Title too long",
  play: async ({ args, canvas, userEvent }) => {
    const title = canvas.getByRole("textbox", { name: TITLE });
    const create = canvas.getByRole("button", { name: "Create" });
    await expect(create).toBeDisabled();
    await userEvent.type(title, "  {Enter}");
    await expect(create).toBeDisabled();
    await userEvent.type(title, "a");
    await expect(create).toBeEnabled();

    await userEvent.clear(title);
    // Each one is two for the browser, and one for people.
    await userEvent.paste("🐺".repeat(40));
    await expect(create).toBeEnabled();
    await userEvent.type(title, "a{Enter}");
    await expect(create).toBeDisabled();
    await expect(title).toHaveAccessibleDescription("A title has 40 characters at most.");
    await expect(mocked(args.onCreate)).not.toHaveBeenCalled();
  },
};

export const Left: Story = {
  tags: ["!dev", "!autodocs"],
  play: async ({ args, canvas, userEvent }) => {
    await userEvent.type(canvas.getByRole("textbox", { name: TITLE }), "Late Shift");
    await userEvent.click(canvas.getByRole("button", { name: "Cancel" }));
    await expect(mocked(args.onClose)).toHaveBeenCalledOnce();
    await expect(mocked(args.onCreate)).not.toHaveBeenCalled();
  },
};
