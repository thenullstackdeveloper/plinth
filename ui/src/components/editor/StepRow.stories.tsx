import type { Meta, StoryObj } from "@storybook/react-vite";
import { expect, fn, mocked } from "storybook/test";

import { DEFAULT_EDITOR } from "../../../e2e/fakeBackend";
import { StepRow } from "./StepRow";

const { template } = DEFAULT_EDITOR;

const meta = {
  title: "Components/StepRow",
  component: StepRow,
  parameters: { window: "settings" },
  args: {
    template,
    step: { kind: "keys", keys: ["shift+m"], holdMs: null },
    index: 1,
    count: 3,
    onStep: fn(),
    onMove: fn(),
    onDuplicate: fn(),
    onRemove: fn(),
  },
  render: (args) => (
    <main className="settings-window">
      <ol className="step-list">
        <StepRow {...args} />
      </ol>
    </main>
  ),
} satisfies Meta<typeof StepRow>;

export default meta;
type Story = StoryObj<typeof meta>;

export const AKey: Story = {
  play: async ({ args, canvas, userEvent }) => {
    await userEvent.click(canvas.getByRole("button", { name: "Hold" }));
    await expect(mocked(args.onStep).mock.calls[0][0]).toEqual({ kind: "keys", keys: ["shift+m"], holdMs: 500 });
    await userEvent.click(canvas.getByRole("button", { name: "Move up" }));
    await expect(mocked(args.onMove).mock.calls).toEqual([[0]]);
  },
};

export const Held: Story = { args: { step: { kind: "keys", keys: ["m"], holdMs: 800 } } };

export const AWait: Story = {
  args: { step: { kind: "wait", ms: 200 } },
  play: async ({ canvas }) => {
    await expect(canvas.getByRole("spinbutton", { name: "Milliseconds to wait" })).toHaveValue(200);
  },
};

export const GoingSomewhere: Story = { args: { step: { kind: "app", action: "app.open_folder:raid" } } };

export const SeveralKeys: Story = {
  args: { step: { kind: "keys", keys: ["c", "b"], holdMs: null } },
  play: async ({ canvas }) => {
    await expect(canvas.getByText("C, B")).toBeVisible();
    await expect(canvas.queryByRole("button", { name: "Hold" })).toBeNull();
  },
};

export const WhereOneFalls: Story = { args: { drop: "before" } };
