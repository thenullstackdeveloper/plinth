import type { Meta, StoryObj } from "@storybook/react-vite";
import { expect, fn, mocked } from "storybook/test";

import { named } from "../../testing/templates";
import { TemplateRow } from "./TemplateRow";

const PUT = /^Put\b.*\bon the panel\b/;
const EDIT = /^Edit\b/;
const DUPLICATE = /^Duplicate\b/;

const meta = {
  title: "Components/TemplateRow",
  component: TemplateRow,
  parameters: { window: "settings" },
  args: {
    template: { ...named("raid/", "raid/"), game: "V Rising", applications: ["V Rising", "Discord"] },
    own: true,
    onPanel: false,
    locked: false,
    onPut: fn(),
    onEdit: fn(),
    onDuplicate: fn(),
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
  args: { onPanel: true, template: { ...named("builtin:desktop/", "desktop/"), game: "Windows" }, own: false },
  play: async ({ args, canvas, userEvent }) => {
    await expect(canvas.getByRole("listitem")).toHaveTextContent("On the panel");
    await expect(canvas.queryByRole("button", { name: PUT })).toBeNull();
    await userEvent.click(canvas.getByRole("button", { name: EDIT }));
    await expect(mocked(args.onEdit)).toHaveBeenCalledTimes(1);
    await expect(mocked(args.onPut)).not.toHaveBeenCalled();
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
