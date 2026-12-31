import type { Meta, StoryObj } from "@storybook/react-vite";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { expect, fn, mocked, waitFor, within } from "storybook/test";

import { type FakeOptions, fakeSetup, type FakeTemplate, fakeWindow } from "../../../e2e/fakeBackend";
import { LibraryView } from "./LibraryView";

const RAID: FakeTemplate = { key: "raid/", label: "raid/", game: "V Rising" };
const BROKEN: FakeTemplate = {
  key: "broken.yaml",
  label: "broken (invalid)",
  game: "Enshrouded",
  refuse: "components `a` and `b` share a cell on page main",
};
const DESKTOP: FakeTemplate = { key: "builtin:desktop/", label: "Night Shift", game: "Windows" };

const PUT = /^Put\b.*\bon the panel\b/;

/** What the fake backend puts on a window for `@tauri-apps/api`. */
type Internals = {
  invoke: (cmd: string, args?: unknown) => Promise<unknown>;
  transformCallback: (callback: (payload: unknown) => void) => number;
};

/** The fake backend of the e2e tests under the mocks of Tauri. */
function backend(options: FakeOptions) {
  const fake: Record<string, unknown> = {};
  fakeWindow(fakeSetup(options), fake);
  const rust = fake.__TAURI_INTERNALS__ as Internals;
  mocked(invoke).mockReset();
  mocked(listen).mockReset();
  mocked(invoke).mockImplementation((cmd: string, args?: unknown) => rust.invoke(cmd, args));
  mocked(listen).mockImplementation(async (event, handler) => {
    const id = rust.transformCallback(handler as (payload: unknown) => void);
    await rust.invoke("plugin:event|listen", { event, handler: id });
    return () => void rust.invoke("plugin:event|unlisten", { eventId: id });
  });
}

type Canvas = Pick<ReturnType<typeof within>, "findByRole">;

/** The rows of the list `name`. */
const rowsOf = async (canvas: Canvas, name: "My templates" | "Built-in") =>
  within(await canvas.findByRole("list", { name })).getAllByRole("listitem");

const meta = {
  title: "Views/LibraryView",
  component: LibraryView,
  parameters: { window: "settings" },
  args: { onError: fn(), onEdit: fn(), onCreated: fn() },
  render: (args) => (
    <main className="settings-window">
      <LibraryView {...args} />
    </main>
  ),
} satisfies Meta<typeof LibraryView>;

export default meta;
type Story = StoryObj<typeof meta>;

export const MineAndBuiltIn: Story = {
  name: "Both groups",
  beforeEach: () =>
    backend({
      templates: { builtin: [DESKTOP], user: [BROKEN, RAID] },
      applications: { saved: [{ program: "vrising.exe", name: "The game", template: "raid/" }] },
    }),
  play: async ({ canvas }) => {
    const mine = await rowsOf(canvas, "My templates");
    await expect(mine).toHaveLength(2);
    await expect(mine[0]).toHaveTextContent("components a and b share a cell on page main");
    await expect(mine[1]).toHaveTextContent("V Rising");
    await expect(mine[1]).toHaveTextContent("The game");
    const builtIn = await rowsOf(canvas, "Built-in");
    await expect(builtIn).toHaveLength(1);
    await expect(builtIn[0]).toHaveTextContent("On the panel");
    // One can be made here too now.
    for (const name of ["New template", "Import Stream Deck profile…", "Reload templates", "Open templates folder"]) {
      await expect(canvas.getByRole("button", { name })).toBeEnabled();
    }
  },
};

export const WithoutMine: Story = {
  name: "Without my templates",
  beforeEach: () => backend({ templates: { builtin: [DESKTOP], user: [] } }),
  play: async ({ canvas }) => {
    await expect(await rowsOf(canvas, "Built-in")).toHaveLength(1);
    await expect(canvas.getByText("(none)")).toBeVisible();
  },
};

export const LockedPanel: Story = {
  beforeEach: () => backend({ locked: true, templates: { builtin: [DESKTOP], user: [RAID] } }),
  play: async ({ canvas }) => {
    await waitFor(() => expect(canvas.getByRole("button", { name: PUT })).toBeDisabled());
  },
};
