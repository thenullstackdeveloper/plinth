import type { Meta, StoryObj } from "@storybook/react-vite";
import { invoke } from "@tauri-apps/api/core";
import { expect, mocked, within } from "storybook/test";

import { DEFAULT_EDITOR } from "../../../e2e/fakeBackend";
import { useEditorStore } from "../../store/editorStore";
import { PagesPane } from "./PagesPane";

type State = ReturnType<typeof useEditorStore.getState>;

const { template } = DEFAULT_EDITOR;

/** The store with the template of the tests opened at its pages, and `state`. */
function opened(state: Partial<State> = {}) {
  // Nothing is wrong with any draft.
  mocked(invoke).mockResolvedValue(null);
  useEditorStore.setState({
    ...useEditorStore.getInitialState(),
    editor: DEFAULT_EDITOR,
    saved: template,
    template,
    page: "/menus",
    pane: "pages",
    ...state,
  });
}

/** The pane with the images the store has, as the section of the buttons gives them. */
function Pane() {
  const { pictures, editor } = useEditorStore();
  return <PagesPane images={{ ...pictures, ...editor?.images }} />;
}

const meta = {
  title: "Components/PagesPane",
  component: PagesPane,
  args: { images: {} },
  parameters: { window: "settings" },
  beforeEach: () => opened(),
  render: () => (
    <main className="settings-window">
      <Pane />
    </main>
  ),
} satisfies Meta<typeof PagesPane>;

export default meta;
type Story = StoryObj<typeof meta>;

export const APageChosen: Story = {
  name: "Page chosen",
  play: async ({ canvas }) => {
    const pane = within(await canvas.findByRole("region", { name: "Pages and folders" }));
    await expect(pane.getByRole("treeitem", { name: /^Menus/ })).toHaveAttribute("aria-selected", "true");
    await expect(pane.getByRole("textbox", { name: "Name of the page" })).toHaveValue("Menus");
    await expect(pane.queryByRole("alert")).toBeNull();
  },
};

/** One is added inside it, and it has a card of its own. */
export const AFolderChosen: Story = {
  name: "Folder chosen",
  play: async ({ canvas, userEvent }) => {
    await userEvent.click(await canvas.findByRole("treeitem", { name: /^Raid/ }));
    await expect(canvas.getByRole("treeitem", { name: /^Raid/ })).toHaveAttribute("aria-selected", "true");
    await expect(canvas.getByRole("button", { name: "Add a page inside" })).toBeEnabled();
    await expect(canvas.queryByRole("button", { name: "Delete the page" })).toBeNull();
    await expect(canvas.getByRole("textbox", { name: "Name of the folder" })).toHaveValue("Raid");
    await expect(canvas.getByRole("button", { name: "Delete the folder" })).toBeEnabled();
  },
};

/** What is of all of it has a card of its own, and the page in sight stays. */
export const TheWholeTemplateChosen: Story = {
  name: "Whole template chosen",
  beforeEach: () => opened({ template: { ...template, theme: { base: "neon", own: 2 } } }),
  play: async ({ canvas, userEvent }) => {
    const whole = await canvas.findByRole("treeitem", { name: /^The whole template/ });
    await expect(canvas.queryByRole("radiogroup")).toBeNull();
    await userEvent.click(whole);
    await expect(whole).toHaveAttribute("aria-selected", "true");
    await expect(canvas.getAllByRole("treeitem", { selected: true })).toHaveLength(1);
    await expect(canvas.getByRole("radio", { name: "Neon" })).toBeChecked();
    await expect(canvas.queryByRole("textbox")).toBeNull();
    await expect(useEditorStore.getState().page).toBe("/menus");
    await userEvent.click(canvas.getByRole("radio", { name: "Glass" }));
    await expect(useEditorStore.getState().template?.theme).toEqual({ base: "cristal", own: 2 });
    await userEvent.click(canvas.getByRole("button", { name: "Remove them" }));
    await expect(useEditorStore.getState().template?.theme).toEqual({ base: "cristal", own: 0 });
  },
};

export const NoRoomForAFolder: Story = {
  name: "No room left",
  beforeEach: () => opened({ page: "/combat", refused: { why: "noRoomForFolder" } }),
  play: async ({ canvas }) => {
    await expect(await canvas.findByRole("alert")).toHaveTextContent(/\bno room\b/);
    await expect(canvas.getByRole("button", { name: "Add a folder" })).toBeEnabled();
  },
};

/** Its pages and those of the folders inside it, and what led there. */
export const AFolderIsAskedToo: Story = {
  name: "Folder asked before",
  play: async ({ canvas, userEvent }) => {
    await userEvent.click(await canvas.findByRole("treeitem", { name: /^Raid/ }));
    await userEvent.click(canvas.getByRole("button", { name: "Delete the folder" }));
    const asked = within(await canvas.findByRole("dialog", { name: /Raid/ }));
    await expect(asked.getAllByRole("listitem").map((one) => one.textContent)).toEqual([
      expect.stringMatching(/Marks.*2 buttons/),
      expect.stringMatching(/Raid.*Menus/),
    ]);
    await expect(useEditorStore.getState().template?.folders).toHaveLength(1);
  },
};

export const APageThatCannotGo: Story = {
  name: "Page that stays",
  beforeEach: () => opened({ refused: { message: "There would be no way back from the folder `Raid`.", original: null } }),
  play: async ({ canvas }) => {
    await expect(await canvas.findByRole("alert")).toHaveTextContent("There would be no way back from the folder Raid.");
  },
};

export const AskedBeforeItGoes: Story = {
  name: "Asked before",
  play: async ({ canvas, userEvent }) => {
    await userEvent.click(await canvas.findByRole("treeitem", { name: /^Combat/ }));
    await userEvent.click(canvas.getByRole("button", { name: "Delete the page" }));
    await expect(await canvas.findByRole("dialog", { name: /Combat/ })).toBeVisible();
    await expect(useEditorStore.getState().template?.pages).toHaveLength(3);
  },
};
