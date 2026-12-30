import type { Meta, StoryObj } from "@storybook/react-vite";
import { expect, fn, mocked } from "storybook/test";

import { DEFAULT_EDITOR } from "../../../e2e/fakeBackend";
import { ButtonSize } from "./ButtonSize";

const [MAP] = DEFAULT_EDITOR.template.buttons;
const EVERY = ["One row less", "One row more", "One column less", "One column more"];

const meta = {
  title: "Components/ButtonSize",
  component: ButtonSize,
  parameters: { window: "settings" },
  args: { button: { ...MAP, rowSpan: 2, colSpan: 3 }, onSize: fn() },
  render: (args) => (
    <main className="settings-window">
      <ButtonSize {...args} />
    </main>
  ),
} satisfies Meta<typeof ButtonSize>;

export default meta;
type Story = StoryObj<typeof meta>;

export const SeveralCells: Story = {
  play: async ({ canvas }) => {
    const size = canvas.getByRole("group", { name: "Size" });
    await expect(size).toHaveTextContent(/Height\D*2\D.*Width\D*3/);
    for (const name of EVERY) await expect(canvas.getByRole("button", { name })).toHaveAttribute("title", name);
  },
};

export const OneCell: Story = {
  args: { button: MAP },
  play: async ({ canvas }) => {
    await expect(canvas.getByRole("group", { name: "Size" })).toHaveTextContent(/Height\D*1\D.*Width\D*1/);
  },
};

export const OneCellIsTheLeast: Story = {
  tags: ["!dev", "!autodocs"],
  args: { button: { ...MAP, rowSpan: 1, colSpan: 2 } },
  play: async ({ args, canvas, userEvent }) => {
    await expect(canvas.getByRole("button", { name: "One row less" })).toBeDisabled();
    await expect(canvas.getByRole("button", { name: "One row more" })).toBeEnabled();
    await userEvent.click(canvas.getByRole("button", { name: "One column less" }));
    await expect(mocked(args.onSize).mock.calls).toEqual([[{ rowSpan: 1, colSpan: 1 }]]);
    // It will be off then.
    await expect(canvas.getByRole("button", { name: "One column more" })).toHaveFocus();
  },
};

export const Disabled: Story = {
  args: { disabled: true },
  play: async ({ canvas }) => {
    for (const name of EVERY) await expect(canvas.getByRole("button", { name })).toBeDisabled();
  },
};

/** The other side stays as it is. */
export const EachOneChangesOneSide: Story = {
  tags: ["!dev", "!autodocs"],
  play: async ({ args, canvas, userEvent }) => {
    for (const name of EVERY) await userEvent.click(canvas.getByRole("button", { name }));
    await expect(mocked(args.onSize).mock.calls).toEqual([
      [{ rowSpan: 1, colSpan: 3 }],
      [{ rowSpan: 3, colSpan: 3 }],
      [{ rowSpan: 2, colSpan: 2 }],
      [{ rowSpan: 2, colSpan: 4 }],
    ]);
  },
};
