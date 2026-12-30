import type { Meta, StoryObj } from "@storybook/react-vite";
import { expect, fn, mocked } from "storybook/test";

import { DEFAULT_EDITOR } from "../../../e2e/fakeBackend";
import { EditorPanel, spotKey } from "./EditorPanel";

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

const gap = spotKey({ ...template.buttons[0], row: 1, col: 1 });
const lock = spotKey({ place: { kind: "sidebar" }, row: 0, col: 0 });

/** A button over a gap, where it fits. */
export const OverAGap: Story = {
  args: { onAdd: fn(), dragged: "map", over: { spot: gap, fits: true } },
  play: async ({ canvasElement }) => {
    await expect(canvasElement.querySelectorAll('[data-drop="yes"]')).toHaveLength(1);
  },
};

/** A button of the page over the sidebar, where it cannot go. */
export const OverNowhere: Story = {
  args: { onAdd: fn(), dragged: "map", over: { spot: lock, fits: false } },
  play: async ({ canvasElement }) => {
    await expect(canvasElement.querySelectorAll('[data-drop="no"]')).toHaveLength(1);
  },
};

export const ChoosingOneCallsOnChoose: Story = {
  tags: ["!dev", "!autodocs"],
  play: async ({ args, canvas, userEvent }) => {
    await userEvent.click(canvas.getByRole("button", { name: "Lock" }));
    await expect(mocked(args.onChoose).mock.calls).toEqual([["lock"]]);
  },
};

/** Only the one that is chosen, on a page, has a corner to pull. */
export const WithACorner: Story = {
  args: { onSize: fn() },
  play: async ({ canvas, canvasElement }) => {
    await expect(canvasElement.querySelectorAll("[data-corner]")).toHaveLength(1);
    await expect(canvas.getByRole("button", { name: "Map" }).querySelector("[data-corner]")).toBeVisible();
  },
};

export const InTheSidebarThereIsNoCorner: Story = {
  tags: ["!dev", "!autodocs"],
  args: { onSize: fn(), chosen: "lock" },
  play: async ({ canvas, canvasElement }) => {
    await expect(canvas.getByRole("button", { name: "Lock" })).toHaveAttribute("aria-pressed", "true");
    await expect(canvasElement.querySelectorAll("[data-corner]")).toHaveLength(0);
  },
};

export const ShiftChangesTheSizeAndNotThePlace: Story = {
  tags: ["!dev", "!autodocs"],
  args: { onSize: fn(), onNudge: fn() },
  play: async ({ args, canvas, userEvent }) => {
    canvas.getByRole("button", { name: "Map" }).focus();
    await userEvent.keyboard("{Control>}{Shift>}{ArrowRight}{ArrowDown}{/Shift}{ArrowRight}{/Control}");
    const [map] = template.buttons;
    await expect(mocked(args.onSize!).mock.calls).toEqual([
      [map, { rowSpan: 1, colSpan: 2 }],
      [map, { rowSpan: 2, colSpan: 1 }],
    ]);
    await expect(mocked(args.onNudge!).mock.calls, "without Shift it moves").toEqual([[map, 0, 1]]);
  },
};
