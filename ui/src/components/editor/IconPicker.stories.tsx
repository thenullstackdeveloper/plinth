import type { Meta, StoryObj } from "@storybook/react-vite";
import { invoke } from "@tauri-apps/api/core";
import { expect, fn, mocked, waitFor } from "storybook/test";

import { fakeSetup, fakeWindow, ICON_BATCH } from "../../../e2e/fakeBackend";
import { IconPicker } from "./IconPicker";

/** The icons of the fake backend of the e2e tests, under the mock of Tauri. */
function backend() {
  const fake: Record<string, unknown> = {};
  fakeWindow(fakeSetup(), fake);
  const rust = fake.__TAURI_INTERNALS__ as { invoke: (cmd: string, args?: unknown) => Promise<unknown> };
  mocked(invoke).mockImplementation((cmd: string, args?: unknown) => rust.invoke(cmd, args));
}

const meta = {
  title: "Components/IconPicker",
  component: IconPicker,
  parameters: { window: "settings" },
  args: { chosen: "lucide:map", onPick: fn(), onClose: fn() },
  beforeEach: () => backend(),
  render: (args) => (
    <main className="settings-window">
      <IconPicker {...args} />
    </main>
  ),
} satisfies Meta<typeof IconPicker>;

export default meta;
type Story = StoryObj<typeof meta>;

export const EveryIcon: Story = {
  play: async ({ canvas, canvasElement }) => {
    await expect(await canvas.findByRole("dialog", { name: "Choose an icon" })).toBeVisible();
    await expect(await canvas.findByRole("button", { name: "lucide:map" })).toHaveAttribute("aria-pressed", "true");
    await expect(canvasElement.querySelectorAll(".icon-picker__icons button")).toHaveLength(ICON_BATCH);
  },
};

export const Found: Story = {
  args: { chosen: null },
  play: async ({ canvas, canvasElement, userEvent }) => {
    await userEvent.type(await canvas.findByRole("searchbox"), "sword");
    await waitFor(() => expect(canvasElement.querySelectorAll(".icon-picker__icons button")).toHaveLength(4));
    await expect(canvasElement.querySelector('.icon-picker__icons [aria-pressed="true"]')).toBeNull();
  },
};

export const NoneFound: Story = {
  play: async ({ canvas, canvasElement, userEvent }) => {
    await userEvent.type(await canvas.findByRole("searchbox"), "espada");
    await waitFor(() => expect(canvasElement.querySelector(".icon-picker__none")).toBeVisible());
    await expect(canvasElement.querySelector(".icon-picker__none")).toHaveTextContent("English");
  },
};

export const PickingOneGivesItsDrawing: Story = {
  tags: ["!dev", "!autodocs"],
  play: async ({ args, canvas, userEvent }) => {
    await userEvent.click(await canvas.findByRole("button", { name: "lucide:swords" }));
    await expect(mocked(args.onPick).mock.calls).toEqual([
      ["lucide:swords", { uri: expect.stringContaining("data:image/svg+xml;base64,"), mask: true }],
    ]);
  },
};
