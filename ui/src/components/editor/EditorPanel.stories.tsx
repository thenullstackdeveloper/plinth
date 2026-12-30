import type { Meta, StoryObj } from "@storybook/react-vite";
import { expect, fn, mocked } from "storybook/test";

import { DEFAULT_EDITOR } from "../../../e2e/fakeBackend";
import { EditorPanel } from "./EditorPanel";

const { template, images, launchers } = DEFAULT_EDITOR;

const meta = {
  title: "Components/EditorPanel",
  component: EditorPanel,
  parameters: { window: "settings" },
  args: { template, images, launchers, page: "/menus", chosen: "map", onChoose: fn() },
  // Alone in its window, whose colours and letters it takes.
  render: (args) => (
    <main className="settings-window">
      <EditorPanel {...args} />
    </main>
  ),
} satisfies Meta<typeof EditorPanel>;

export default meta;
type Story = StoryObj<typeof meta>;

export const APage: Story = {
  play: async ({ canvas }) => {
    const names = canvas.getAllByRole("button").map((button) => button.getAttribute("aria-label"));
    await expect(names).toEqual(["Map", "Build", "Heal", "Raid", "Lock"]);
    await expect(canvas.getByRole("button", { name: "Map" })).toHaveAttribute("aria-pressed", "true");
  },
};

export const InAFolder: Story = { args: { page: "raid/marks", chosen: null } };

/** Six rows of twenty-four buttons, the most a large panel has. */
export const ManyButtons: Story = {
  args: {
    template: {
      ...template,
      pages: template.pages.map((page) => ({ ...page, rows: 6, cols: 24 })),
      buttons: Array.from({ length: 144 }, (_, at) => ({
        ...template.buttons[0],
        id: `b${at}`,
        label: `Button ${at}`,
        row: Math.floor(at / 24),
        col: at % 24,
      })),
    },
  },
};

export const AnAbsentButton: Story = {
  args: {
    template: {
      ...template,
      buttons: template.buttons.map((button) =>
        button.id === "build" ? { ...button, onPanel: { kind: "noLauncher", name: "discord" } } : button,
      ),
    },
  },
};

export const ChoosingOneCallsOnChoose: Story = {
  tags: ["!dev", "!autodocs"],
  play: async ({ args, canvas, userEvent }) => {
    await userEvent.click(canvas.getByRole("button", { name: "Lock" }));
    await expect(mocked(args.onChoose).mock.calls).toEqual([["lock"]]);
  },
};
