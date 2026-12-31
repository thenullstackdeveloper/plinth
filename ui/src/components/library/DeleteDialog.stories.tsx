import type { Meta, StoryObj } from "@storybook/react-vite";
import { expect, fn, mocked, within } from "storybook/test";

import { comesBackWithout } from "../../testing/deleting";
import { named } from "../../testing/templates";
import { DeleteDialog } from "./DeleteDialog";

const DELETE = /^Delete\b/;
const PANEL = /\bon the panel\b/i;
const CHANGES = /\bunsaved changes\b/i;

const meta = {
  title: "Components/DeleteDialog",
  component: DeleteDialog,
  parameters: { window: "settings" },
  args: {
    template: { ...named("raid/", "Raid"), game: "V Rising" },
    onPanel: false,
    isChoice: false,
    hasChanges: false,
    noBin: false,
    onDelete: fn(),
    onClose: fn(),
  },
  render: (args) => (
    <main className="settings-window">
      <DeleteDialog {...args} />
    </main>
  ),
} satisfies Meta<typeof DeleteDialog>;

export default meta;
type Story = StoryObj<typeof meta>;

/** The question, which names the template, and what it says. */
async function asked(canvas: Pick<ReturnType<typeof within>, "findByRole">) {
  const dialog = await canvas.findByRole("dialog", { name: /^Delete\b.*\bRaid\b.*\?$/ });
  await expect(dialog).toBeVisible();
  return { dialog, says: dialog.innerText };
}

export const NowhereElse: Story = {
  play: async ({ args, canvas, userEvent }) => {
    const { dialog, says } = await asked(canvas);
    // Where it goes, and that it can come back. Of the rest there is nothing to say.
    await expect(says).toMatch(/\bRecycle Bin\b/);
    await expect(says).toMatch(/\brestore\b/i);
    for (const other of [PANEL, CHANGES, /\bNight Shift\b/]) await expect(says).not.toMatch(other);
    await expect(comesBackWithout(says)).toBe(false);

    await userEvent.click(within(dialog).getByRole("button", { name: DELETE }));
    await expect(mocked(args.onDelete)).toHaveBeenCalledOnce();
    await expect(mocked(args.onClose)).not.toHaveBeenCalled();
  },
};

export const OnThePanel: Story = {
  args: { onPanel: true },
  play: async ({ canvas }) => {
    const { says } = await asked(canvas);
    await expect(says).toMatch(PANEL);
    await expect(says).toMatch(/\bRecycle Bin\b/);
    await expect(says).not.toMatch(CHANGES);
  },
};

/** Off this computer the panel has nothing on it, only what it will have. */
export const ReadyForThePanel: Story = {
  name: "Panel off",
  args: { onPanel: true, panelOff: true, next: "Mist" },
  play: async ({ canvas }) => {
    const { says } = await asked(canvas);
    await expect(says).toContain("It is ready for the panel, which will have Mist instead.");
    await expect(says).not.toMatch(PANEL);
  },
};

/** Taken back from the bin it is in the list again, but no application has it. */
export const UsedByApplications: Story = {
  name: "Used by applications",
  args: { template: { ...named("raid/", "Raid"), applications: ["The game", "The chat"] } },
  play: async ({ canvas }) => {
    const { says } = await asked(canvas);
    for (const name of ["The game", "The chat"]) await expect(says).toContain(name);
    await expect(comesBackWithout(says)).toBe(true);
    await expect(says).not.toMatch(PANEL);
  },
};

export const WithChanges: Story = {
  args: { hasChanges: true },
  play: async ({ canvas }) => {
    const { says } = await asked(canvas);
    await expect(says).toMatch(CHANGES);
    await expect(says).not.toMatch(PANEL);
  },
};

/** The panel shows the one of an application, and stays; what comes after it is another one. */
export const BehindAnApplication: Story = {
  name: "Behind an application",
  args: { isChoice: true },
  play: async ({ canvas }) => {
    const { says } = await asked(canvas);
    await expect(says).toMatch(/\bNight Shift\b/);
  },
};

export const ChosenWithThePanelOff: Story = {
  name: "Chosen, panel off",
  args: { isChoice: true, panelOff: true },
  play: async ({ canvas }) => {
    const { says } = await asked(canvas);
    await expect(says).toMatch(/\bthe one you chose\b/);
    await expect(says).toMatch(/\bNight Shift\b/);
    await expect(says).not.toMatch(/\bdoes not change now\b/);
  },
};

export const WithoutABin: Story = {
  name: "Without a bin",
  args: { noBin: true },
  play: async ({ args, canvas, userEvent }) => {
    const { dialog, says } = await asked(canvas);
    await expect(says).toMatch(/\bRecycle Bin\b/);
    await expect(says).toMatch(/\b(for good|permanently)\b/i);
    // It could not be.
    await expect(says).not.toMatch(/\brestore\b/i);
    await expect(mocked(args.onDelete)).not.toHaveBeenCalled();
    await userEvent.click(within(dialog).getByRole("button", { name: DELETE }));
    await expect(mocked(args.onDelete)).toHaveBeenCalledOnce();
  },
};

export const Left: Story = {
  tags: ["!dev", "!autodocs"],
  play: async ({ args, canvas, userEvent }) => {
    const { dialog } = await asked(canvas);
    // Enter, pressed without reading, deletes nothing.
    await expect(within(dialog).getByRole("button", { name: DELETE })).not.toHaveFocus();
    await userEvent.click(within(dialog).getByRole("button", { name: "Cancel" }));
    await expect(mocked(args.onClose)).toHaveBeenCalledOnce();
    await expect(mocked(args.onDelete)).not.toHaveBeenCalled();
  },
};
