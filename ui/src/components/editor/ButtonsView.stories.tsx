import type { Meta, StoryObj } from "@storybook/react-vite";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { expect, mocked, waitFor } from "storybook/test";

import { type FakeEditor, fakeSetup, fakeWindow } from "../../../e2e/fakeBackend";
import { useEditorStore } from "../../store/editorStore";
import { ButtonsView } from "./ButtonsView";

/** What the fake backend puts on a window for `@tauri-apps/api`. */
type Internals = {
  invoke: (cmd: string, args?: unknown) => Promise<unknown>;
  transformCallback: (callback: (payload: unknown) => void) => number;
};

/** The fake backend of the e2e tests under the mocks of Tauri, with nothing opened yet. */
function backend(editor: FakeEditor = {}) {
  const fake: Record<string, unknown> = {};
  fakeWindow(fakeSetup({ editor }), fake);
  const rust = fake.__TAURI_INTERNALS__ as Internals;
  mocked(invoke).mockImplementation((cmd: string, args?: unknown) => rust.invoke(cmd, args));
  mocked(listen).mockImplementation(async (event, handler) => {
    const id = rust.transformCallback(handler as (payload: unknown) => void);
    await rust.invoke("plugin:event|listen", { event, handler: id });
    return () => void rust.invoke("plugin:event|unlisten", { eventId: id });
  });
  useEditorStore.setState(useEditorStore.getInitialState());
}

const meta = {
  title: "Views/ButtonsView",
  component: ButtonsView,
  parameters: { window: "settings" },
  beforeEach: () => backend(),
  render: () => (
    <main className="settings-window">
      <ButtonsView />
    </main>
  ),
} satisfies Meta<typeof ButtonsView>;

export default meta;
type Story = StoryObj<typeof meta>;

export const Opened: Story = {
  play: async ({ canvas }) => {
    await expect(await canvas.findByRole("region", { name: "Map" })).toBeVisible();
    await expect(canvas.getByRole("status")).toHaveTextContent("Everything is saved.");
    await expect(canvas.getByRole("button", { name: "Save" })).toBeDisabled();
  },
};

export const WithChanges: Story = {
  play: async ({ canvas, userEvent }) => {
    await userEvent.click(await canvas.findByRole("button", { name: /^Press (a new|the) key/ }));
    await userEvent.keyboard("[KeyH]");
    await expect(canvas.getByRole("status")).toHaveTextContent("There are unsaved changes.");
    await expect(canvas.getByRole("button", { name: "Save" })).toBeEnabled();
  },
};

export const OfPlinth: Story = {
  beforeEach: () => backend({ own: false }),
  play: async ({ canvas }) => {
    await expect(await canvas.findByRole("status")).toHaveTextContent("It comes with Plinth");
  },
};

export const ReadOnly: Story = {
  beforeEach: () => backend({ readOnly: true }),
  play: async ({ canvas }) => {
    await expect(await canvas.findByRole("button", { name: /^Press (a new|the) key/ })).toBeDisabled();
  },
};

export const ARefusedSaveSaysWhy: Story = {
  name: "Refused save",
  beforeEach: () => backend({ refuse: { message: "The file of `editor` changed.", original: null } }),
  play: async ({ canvas, userEvent }) => {
    await userEvent.click(await canvas.findByRole("button", { name: /^Press (a new|the) key/ }));
    await userEvent.keyboard("[KeyH]");
    await userEvent.click(canvas.getByRole("button", { name: "Save" }));
    await expect(await canvas.findByRole("alert")).toHaveTextContent("The file of `editor` changed.");
    // The draft stays, to try again.
    await expect(canvas.getByRole("button", { name: /^Press (a new|the) key/ })).toHaveTextContent("H");
    await waitFor(() => expect(canvas.getByRole("button", { name: "Save" })).toBeEnabled());
  },
};
