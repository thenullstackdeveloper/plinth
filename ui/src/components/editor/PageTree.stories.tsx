import type { Meta, StoryObj } from "@storybook/react-vite";
import { expect, fn, mocked, within } from "storybook/test";

import { DEFAULT_EDITOR } from "../../../e2e/fakeBackend";
import type { EditTemplate } from "../../adapters/panelApi";
import { PageTree } from "./PageTree";

const { template } = DEFAULT_EDITOR;

/** The same, with a button of the sidebar that opens the folder. */
const FROM_THE_SIDEBAR: EditTemplate = {
  ...template,
  buttons: template.buttons.map((one) => (one.id === "lock" ? { ...one, tap: { kind: "app", action: "app.open_folder:raid" } } : one)),
};

const meta = {
  title: "Components/PageTree",
  component: PageTree,
  parameters: { window: "settings" },
  args: { template, chosen: "/menus", onChoose: fn(), onMove: fn() },
  render: (args) => (
    <main className="settings-window">
      <PageTree {...args} />
    </main>
  ),
} satisfies Meta<typeof PageTree>;

export default meta;
type Story = StoryObj<typeof meta>;

const level = (item: HTMLElement) => Number(item.getAttribute("aria-level"));

export const PagesAndAFolder: Story = {
  name: "With a folder",
  play: async ({ canvas }) => {
    const items = await canvas.findAllByRole("treeitem");
    await expect(items.map((item) => [level(item), item.getAttribute("aria-selected")])).toEqual([
      // The template as a whole goes before its pages.
      [1, "false"],
      [1, "true"],
      [2, "false"],
      [3, "false"],
      [1, "false"],
    ]);
    for (const [at, name] of ["The whole template", "Menus", "Raid", "Marks", "Combat"].entries()) {
      await expect(items[at]).toHaveAccessibleName(expect.stringContaining(name));
    }
    // The first does not go up, nor the last down, and one that is alone goes nowhere.
    await expect(canvas.getByRole("button", { name: "Move Menus up" })).toBeDisabled();
    await expect(canvas.getByRole("button", { name: "Move Combat down" })).toBeDisabled();
    await expect(within(items[3]).queryAllByRole("button")).toEqual([]);
  },
};

export const FromTheSidebar: Story = {
  args: { template: FROM_THE_SIDEBAR },
  play: async ({ canvas }) => {
    const group = await canvas.findByRole("group", { name: "From the sidebar" });
    await expect(within(group).getAllByRole("treeitem")).toHaveLength(2);
    // The two pages of the root, and the template.
    await expect(canvas.getAllByRole("treeitem")).toHaveLength(5);
  },
};

/** The page without buttons is told apart. */
export const WithAProblem: Story = {
  args: { faulty: "/combat" },
  play: async ({ canvas }) => {
    await expect(await canvas.findByRole("treeitem", { name: /^Combat/ })).toHaveAttribute("data-problem");
    await expect(canvas.getByRole("treeitem", { name: /^Menus/ })).not.toHaveAttribute("data-problem");
  },
};

/** Chosen as a whole, none of its pages is. */
export const TheWholeTemplate: Story = {
  args: { chosen: "template" },
  play: async ({ canvas }) => {
    await expect(await canvas.findByRole("treeitem", { selected: true })).toHaveAccessibleName(/^The whole template/);
    await expect(canvas.getAllByRole("treeitem", { selected: true })).toHaveLength(1);
  },
};

/** One that is new has no name yet, and nobody gave it its id. */
export const AFolderWithoutAName: Story = {
  name: "Folder without name",
  args: {
    template: {
      ...template,
      folders: [{ ...template.folders[0], id: "folder_1", name: null }],
      pages: template.pages.map((page) => (page.place.kind === "page" && page.place.folder === "raid" ? { ...page, place: { ...page.place, folder: "folder_1" } } : page)),
      buttons: template.buttons.map((one) => (one.id === "open_raid" ? { ...one, tap: { kind: "app", action: "app.open_folder:folder_1" } } : one)),
    },
    faulty: "folder:folder_1",
  },
  play: async ({ canvas, canvasElement }) => {
    const folder = (await canvas.findAllByRole("treeitem"))[2];
    await expect(folder).toHaveAttribute("data-problem");
    await expect(folder).toHaveAccessibleName(/\bname\b.*folder/i);
    await expect(canvasElement).not.toHaveTextContent("folder_1");
  },
};

export const ReadOnly: Story = {
  args: { onMove: undefined },
  play: async ({ canvas }) => {
    await expect(await canvas.findAllByRole("treeitem")).toHaveLength(5);
    for (const button of canvas.queryAllByRole("button")) await expect(button).toBeDisabled();
  },
};

export const EachThingCallsItsOwn: Story = {
  tags: ["!dev", "!autodocs"],
  play: async ({ args, canvas, userEvent }) => {
    await userEvent.click(await canvas.findByRole("treeitem", { name: /^Combat/ }));
    await expect(mocked(args.onChoose).mock.calls).toEqual([["/combat"]]);
    await userEvent.click(canvas.getByRole("treeitem", { name: /^Raid/ }));
    await expect(mocked(args.onChoose).mock.lastCall).toEqual(["folder:raid"]);
    await userEvent.click(canvas.getByRole("treeitem", { name: /^The whole template/ }));
    await expect(mocked(args.onChoose).mock.lastCall).toEqual(["template"]);
    // Moving one does not choose it.
    await userEvent.click(canvas.getByRole("button", { name: "Move Combat up" }));
    await expect(mocked(args.onMove!).mock.calls).toEqual([[{ kind: "page", folder: null, page: "combat" }, -1]]);
    await userEvent.click(canvas.getByRole("button", { name: "Move Menus down" }));
    await expect(mocked(args.onMove!).mock.lastCall).toEqual([{ kind: "page", folder: null, page: "menus" }, 1]);
    await expect(mocked(args.onChoose)).toHaveBeenCalledTimes(3);
  },
};
