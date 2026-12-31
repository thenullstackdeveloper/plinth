import type { Meta, StoryObj } from "@storybook/react-vite";
import { invoke } from "@tauri-apps/api/core";
import { expect, fn, mocked } from "storybook/test";

import { DEFAULT_EDITOR } from "../../../e2e/fakeBackend";
import { NO_LOOK } from "../../look";
import { useEditorStore } from "../../store/editorStore";
import { named } from "../../testing/templates";
import { SaveBar } from "./SaveBar";
import { saying } from "../../testing/saying";

type State = ReturnType<typeof useEditorStore.getState>;

const { template } = DEFAULT_EDITOR;
const CHANGED = { ...template, longPressMs: template.longPressMs + 1 };
const OF_PLINTH = { ...DEFAULT_EDITOR, own: false, copyName: "v-rising" };
const COPIED = { name: "v-rising", copy: true, away: false, notShown: null };
const save = fn<State["save"]>();
const readAgain = fn<State["readAgain"]>();

/** The store with the template of the tests opened, and `state`. */
function opened(state: Partial<State> = {}) {
  // It says whether there is something to save.
  mocked(invoke).mockResolvedValue(undefined);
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
  beforeEach: () => opened({ template: CHANGED, dirty: true }),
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
  beforeEach: () => opened({ editor: OF_PLINTH, template: CHANGED, dirty: true }),
  play: async ({ canvas }) => {
    await expect(canvas.getByRole("status")).toHaveTextContent(
      "Saving makes v-rising in My templates, and the panel changes to it.",
    );
    await expect(canvas.getByRole("button", { name: "Save" })).toBeEnabled();
  },
};

export const SavedInACopy: Story = {
  name: "Saved in copy",
  beforeEach: () =>
    opened({
      editor: { ...DEFAULT_EDITOR, label: "v-rising/" },
      justSaved: { ...COPIED, still: null },
    }),
  play: async ({ canvas }) => {
    await expect(canvas.getByRole("status")).toHaveTextContent("Saved in v-rising. The panel has it now.");
  },
};

export const StillWithTheOriginal: Story = {
  name: "Still with original",
  beforeEach: () =>
    opened({
      editor: { ...DEFAULT_EDITOR, label: "v-rising/" },
      justSaved: {
        ...COPIED,
        still: { applications: ["V Rising", "Notes"], reason: { message: "Access is denied.", original: null } },
      },
    }),
  play: async ({ canvas }) => {
    await expect(canvas.getByRole("alert")).toHaveTextContent(
      "Saved in v-rising. The panel has it now. These applications still have the original: V Rising, Notes. Access is denied.",
    );
  },
};

const NO_NAME = {
  reason: "no-name",
  message: "The button needs a name.",
  original: null,
  button: "map",
  face: null,
  gesture: null,
  step: null,
  place: null,
  folder: null,
};

export const WithAProblem: Story = {
  beforeEach: () => opened({ template: CHANGED, dirty: true, problem: NO_NAME, canUndo: true }),
  play: async ({ canvas }) => {
    await expect(canvas.getByRole("alert")).toHaveTextContent("Map: The button needs a name.");
    await expect(canvas.getByRole("button", { name: "Save" })).toBeDisabled();
    await expect(canvas.getByRole("button", { name: "Undo" })).toBeEnabled();
    await expect(canvas.getByRole("button", { name: "Discard" })).toBeEnabled();
  },
};

/** What Rust says has the number of the state, and it is known by its name. */
export const WrongInAState: Story = {
  name: "Wrong state",
  beforeEach: () => {
    const faces = ["on", "off"].map((value) => ({ value, label: null, labelLanguage: null, tap: null, look: NO_LOOK }));
    const template = { ...CHANGED, buttons: CHANGED.buttons.map((one) => (one.id === "map" ? { ...one, shows: true, faces } : one)) };
    const problem = { ...NO_NAME, reason: "template", message: "It takes too long.", face: 1 };
    opened({ template, dirty: true, problem, canUndo: true });
  },
  play: async ({ canvas }) => {
    await expect(canvas.getByRole("alert")).toHaveTextContent("Map (Off): It takes too long.");
  },
};

const RAID = named("raid.yaml", "raid");

export const AnotherOnThePanel: Story = {
  name: "Another on panel",
  beforeEach: () => opened({ template: CHANGED, dirty: true, onPanel: RAID }),
  play: async ({ canvas }) => {
    await expect(canvas.getByText(saying("You are changing editor. The panel shows raid."))).toBeVisible();
  },
};

/** With the panel off this computer: it has nothing yet, and shows nothing. */
export const SavedWithThePanelOff: Story = {
  name: "Saved, panel off",
  beforeEach: () => opened({ isPanelOff: true, justSaved: { ...COPIED, copy: false, still: null } }),
  play: async ({ canvas }) => {
    await expect(canvas.getByRole("status")).toHaveTextContent("Saved. It is ready for the panel.");
  },
};

export const CopiedWithThePanelOff: Story = {
  name: "Copied, panel off",
  beforeEach: () => opened({ isPanelOff: true, justSaved: { ...COPIED, still: null } }),
  play: async ({ canvas }) => {
    await expect(canvas.getByRole("status")).toHaveTextContent("Saved in v-rising. It is ready for the panel.");
  },
};

export const GoesToACopyWithThePanelOff: Story = {
  name: "Copying, panel off",
  beforeEach: () => opened({ editor: OF_PLINTH, template: CHANGED, dirty: true, isPanelOff: true }),
  play: async ({ canvas }) => {
    const status = canvas.getByRole("status");
    await expect(status).toHaveTextContent(/^Saving makes v-rising in My templates\b/);
    await expect(status).not.toHaveTextContent(/\bchanges to it\b/);
  },
};

export const AnotherForThePanel: Story = {
  name: "Another, panel off",
  beforeEach: () => opened({ template: CHANGED, dirty: true, onPanel: RAID, isPanelOff: true }),
  play: async ({ canvas }) => {
    await expect(canvas.getByText(saying("You are changing editor. The one for the panel is raid."))).toBeVisible();
  },
};

export const SavedForLater: Story = {
  beforeEach: () =>
    opened({
      justSaved: {
        name: "tall",
        copy: false,
        away: true,
        still: null,
        notShown: { message: "It needs 7 rows and there are 4.", original: null },
      },
    }),
  play: async ({ canvas }) => {
    await expect(canvas.getByRole("alert")).toHaveTextContent(
      "Saved tall. The panel cannot show it now: It needs 7 rows and there are 4.",
    );
  },
};

export const ChangedOutside: Story = {
  beforeEach: () =>
    opened({
      template: CHANGED,
      dirty: true,
      changedOutside: true,
      error: { message: "The file of `raid` changed since you opened it, so nothing was saved.", original: null },
    }),
  play: async ({ canvas, userEvent }) => {
    await expect(canvas.getByRole("button", { name: "Save" })).toBeDisabled();
    await userEvent.click(canvas.getByRole("button", { name: "Read it again, without my changes" }));
    await expect(mocked(readAgain)).toHaveBeenCalledOnce();
    await userEvent.click(canvas.getByRole("button", { name: "Save mine in a copy" }));
    await expect(mocked(save).mock.calls).toEqual([[true]]);
  },
};

export const WithoutTheirNames: Story = {
  beforeEach: () =>
    opened({
      editor: { ...DEFAULT_EDITOR, label: "v-rising/" },
      justSaved: {
        ...COPIED,
        still: { applications: [], reason: { message: "The list cannot be read.", original: null } },
      },
    }),
  play: async ({ canvas }) => {
    await expect(canvas.getByRole("alert")).toHaveTextContent(
      "Saved in v-rising. The panel has it now. The list cannot be read.",
    );
  },
};

/** It was a file alone and is a folder now: the file is there too, whoever has it. */
export const TheFileStaysToo: Story = {
  tags: ["!dev", "!autodocs"],
  beforeEach: () =>
    opened({
      editor: { ...DEFAULT_EDITOR, label: "v-rising/" },
      justSaved: {
        ...COPIED,
        copy: false,
        folder: "v-rising",
        left: null,
        still: { applications: [], reason: { message: "The list cannot be read.", original: null } },
      },
    }),
  play: async ({ canvas }) => {
    const alert = canvas.getByRole("alert");
    await expect(alert).toHaveTextContent("Saved. The template is the folder v-rising now.");
    await expect(alert).toHaveTextContent("The file it was is still there");
    await expect(alert).toHaveTextContent("The list cannot be read.");
  },
};

/** Neither who has the file nor which one is chosen could be written: each is said, and that the file stays, once. */
export const TheChoiceWasNotNoted: Story = {
  tags: ["!dev", "!autodocs"],
  beforeEach: () =>
    opened({
      editor: { ...DEFAULT_EDITOR, label: "v-rising" },
      justSaved: {
        ...COPIED,
        copy: false,
        folder: "v-rising",
        left: null,
        still: { applications: [], reason: { message: "The list cannot be read.", original: null } },
        unchosen: { message: "The disk is full.", original: null },
      },
    }),
  play: async ({ canvas }) => {
    const alert = canvas.getByRole("alert");
    await expect(alert).toHaveTextContent("Saved. The template is the folder v-rising now.");
    await expect(alert).toHaveTextContent("The list cannot be read.");
    await expect(alert).toHaveTextContent("so the file it was is still there: The disk is full.");
    await expect(alert.textContent!.match(/still there/g)).toHaveLength(1);
  },
};
