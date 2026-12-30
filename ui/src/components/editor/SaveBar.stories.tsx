import type { Meta, StoryObj } from "@storybook/react-vite";
import { expect, fn, mocked } from "storybook/test";

import { DEFAULT_EDITOR } from "../../../e2e/fakeBackend";
import { useEditorStore } from "../../store/editorStore";
import { SaveBar } from "./SaveBar";

type State = ReturnType<typeof useEditorStore.getState>;

const { template } = DEFAULT_EDITOR;
const CHANGED = { ...template, longPressMs: template.longPressMs + 1 };
const OF_PLINTH = { ...DEFAULT_EDITOR, own: false, copyName: "v-rising" };
const save = fn<State["save"]>();
const readAgain = fn<State["readAgain"]>();

/** The store with the template of the tests opened, and `state`. */
function opened(state: Partial<State> = {}) {
  useEditorStore.setState({
    ...useEditorStore.getInitialState(),
    editor: DEFAULT_EDITOR,
    saved: template,
    template,
    save,
    readAgain,
    ...state,
  });
}

const meta = {
  title: "Components/SaveBar",
  component: SaveBar,
  parameters: { window: "settings" },
  beforeEach: () => opened(),
  render: () => (
    <main className="settings-window">
      <SaveBar />
    </main>
  ),
} satisfies Meta<typeof SaveBar>;

export default meta;
type Story = StoryObj<typeof meta>;

export const NothingToSave: Story = {
  play: async ({ canvas }) => {
    await expect(canvas.getByRole("status")).toHaveTextContent("Everything is saved.");
    await expect(canvas.getByRole("button", { name: "Save" })).toBeDisabled();
  },
};

export const WithChanges: Story = {
  beforeEach: () => opened({ template: CHANGED }),
  play: async ({ canvas, userEvent }) => {
    await userEvent.click(canvas.getByRole("button", { name: "Save" }));
    await expect(mocked(save).mock.calls).toEqual([[]]);
  },
};

export const OfPlinth: Story = {
  beforeEach: () => opened({ editor: OF_PLINTH }),
  play: async ({ canvas }) => {
    await expect(canvas.getByRole("status")).toHaveTextContent(
      "It comes with Plinth: your changes go to a copy in My templates.",
    );
  },
};

export const GoesToACopy: Story = {
  name: "Goes to copy",
  beforeEach: () => opened({ editor: OF_PLINTH, template: CHANGED }),
  play: async ({ canvas }) => {
    await expect(canvas.getByRole("status")).toHaveTextContent(
      "Saving makes `v-rising` in My templates, and the panel changes to it.",
    );
    await expect(canvas.getByRole("button", { name: "Save" })).toBeEnabled();
  },
};

export const SavedInACopy: Story = {
  name: "Saved in copy",
  beforeEach: () =>
    opened({
      editor: { ...DEFAULT_EDITOR, label: "v-rising/" },
      justSaved: { copy: true, notShown: null, still: null },
    }),
  play: async ({ canvas }) => {
    await expect(canvas.getByRole("status")).toHaveTextContent("Saved in `v-rising`. The panel has it now.");
  },
};

export const StillWithTheOriginal: Story = {
  name: "Still with original",
  beforeEach: () =>
    opened({
      editor: { ...DEFAULT_EDITOR, label: "v-rising/" },
      justSaved: {
        copy: true,
        notShown: null,
        still: { applications: ["V Rising", "Notes"], reason: { message: "Access is denied.", original: null } },
      },
    }),
  play: async ({ canvas }) => {
    await expect(canvas.getByRole("alert")).toHaveTextContent(
      "Saved in `v-rising`. The panel has it now. These applications still have the original: V Rising, Notes. Access is denied.",
    );
  },
};

export const WithoutTheirNames: Story = {
  beforeEach: () =>
    opened({
      editor: { ...DEFAULT_EDITOR, label: "v-rising/" },
      justSaved: {
        copy: true,
        notShown: null,
        still: { applications: [], reason: { message: "The list cannot be read.", original: null } },
      },
    }),
  play: async ({ canvas }) => {
    await expect(canvas.getByRole("alert")).toHaveTextContent(
      "Saved in `v-rising`. The panel has it now. The list cannot be read.",
    );
  },
};

export const ChangedOutside: Story = {
  beforeEach: () =>
    opened({
      template: CHANGED,
      changedOutside: true,
      error: { message: "The file of `raid` changed since you opened it, so nothing was saved.", original: null },
    }),
  play: async ({ canvas, userEvent }) => {
    await expect(canvas.getByRole("button", { name: "Save" })).toBeDisabled();
    await userEvent.click(canvas.getByRole("button", { name: "Read it again" }));
    await expect(mocked(readAgain)).toHaveBeenCalledOnce();
    await userEvent.click(canvas.getByRole("button", { name: "Save mine in a copy" }));
    await expect(mocked(save).mock.calls).toEqual([[true]]);
  },
};
