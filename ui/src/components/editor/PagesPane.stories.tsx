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

const meta = {
  title: "Components/PagesPane",
  component: PagesPane,
  parameters: { window: "settings" },
  beforeEach: () => opened(),
  render: () => (
    <main className="settings-window">
      <PagesPane />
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

/** One is added inside it. */
export const AFolderChosen: Story = {
  name: "Folder chosen",
  play: async ({ canvas, userEvent }) => {
    await userEvent.click(await canvas.findByRole("treeitem", { name: /^Raid/ }));
    await expect(canvas.getByRole("treeitem", { name: /^Raid/ })).toHaveAttribute("aria-selected", "true");
    await expect(canvas.getByRole("button", { name: "Add a page inside" })).toBeEnabled();
    await expect(canvas.queryByRole("button", { name: "Delete the page" })).toBeNull();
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
