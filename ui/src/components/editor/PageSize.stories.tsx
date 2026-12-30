import type { Meta, StoryObj } from "@storybook/react-vite";
import { expect, fn, mocked } from "storybook/test";

import { DEFAULT_EDITOR } from "../../../e2e/fakeBackend";
import { PageSize } from "./PageSize";

const { template } = DEFAULT_EDITOR;
const [MENUS, COMBAT] = template.pages;
const limits = { maxRows: 6, maxCols: 8, windowRows: 4, windowCols: 6 };

const meta = {
  title: "Components/PageSize",
  component: PageSize,
  parameters: { window: "settings" },
  args: { template, page: { ...MENUS, rows: 3 }, limits, onResize: fn() },
  render: (args) => (
    <main className="settings-window">
      <PageSize {...args} />
    </main>
  ),
} satisfies Meta<typeof PageSize>;

export default meta;
type Story = StoryObj<typeof meta>;

export const RowToSpare: Story = {
  play: async ({ args, canvas, userEvent }) => {
    await userEvent.click(canvas.getByRole("button", { name: "One row less" }));
    await userEvent.click(canvas.getByRole("button", { name: "One column more" }));
    await expect(mocked(args.onResize).mock.calls).toEqual([
      [2, 3],
      [3, 4],
    ]);
    await expect(canvas.getByRole("button", { name: "One column less" }), "it has buttons").toBeDisabled();
  },
};

export const TooLarge: Story = {
  args: { page: { ...COMBAT, rows: 6, cols: 8 } },
  play: async ({ canvas }) => {
    await expect(canvas.getByText("This page does not fit in the window of 900 × 300.")).toBeVisible();
    await expect(canvas.getByRole("button", { name: "One row more" })).toBeDisabled();
  },
};
