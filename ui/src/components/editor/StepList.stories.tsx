import type { Meta, StoryObj } from "@storybook/react-vite";
import { expect, fn, mocked } from "storybook/test";

import { DEFAULT_EDITOR } from "../../../e2e/fakeBackend";
import type { EditStep } from "../../adapters/panelApi";
import { StepList } from "./StepList";

const { template } = DEFAULT_EDITOR;
const STEPS: EditStep[] = [
  { kind: "keys", keys: ["shift+m"], holdMs: 800 },
  { kind: "wait", ms: 200 },
  { kind: "keys", keys: ["c"], holdMs: null },
  { kind: "app", action: "app.next_page" },
];

const meta = {
  title: "Components/StepList",
  component: StepList,
  parameters: { window: "settings" },
  args: { template, steps: STEPS, inLoop: false, onChange: fn() },
  render: (args) => (
    <main className="settings-window">
      <StepList {...args} />
    </main>
  ),
} satisfies Meta<typeof StepList>;

export default meta;
type Story = StoryObj<typeof meta>;

export const FourSteps: Story = {
  play: async ({ args, canvas, userEvent }) => {
    await expect(canvas.getAllByRole("listitem")).toHaveLength(4);
    await expect(canvas.getByText("4 of 16 steps")).toBeVisible();
    await expect(canvas.getByText("1080 of 3000 ms")).toBeVisible();
    await userEvent.click(canvas.getAllByRole("button", { name: "Move down" })[0]);
    const [first, second, ...rest] = STEPS;
    await expect(mocked(args.onChange).mock.calls[0][0]).toEqual([second, first, ...rest]);
  },
};

export const NoSteps: Story = {
  args: { steps: [] },
  play: async ({ args, canvas, userEvent }) => {
    await expect(canvas.getByText("No steps. Add the first one or record the keys.")).toBeVisible();
    await userEvent.click(canvas.getByRole("button", { name: "Key" }));
    await expect(canvas.getByRole("button", { name: "Press the key…" })).toHaveFocus();
    await userEvent.keyboard("[KeyH]");
    await expect(mocked(args.onChange).mock.calls[0][0]).toEqual([{ kind: "keys", keys: ["h"], holdMs: null }]);
  },
};

export const WithAProblem: Story = {
  args: { faulty: 3 },
  play: async ({ canvas }) => {
    const marked = canvas.getAllByRole("listitem").map((row) => row.hasAttribute("data-problem"));
    await expect(marked).toEqual([false, false, true, false]);
  },
};

export const OnALoop: Story = {
  args: { steps: STEPS.slice(0, 3), inLoop: true },
  play: async ({ canvas }) => {
    await expect(canvas.queryByRole("button", { name: "Go to…" })).toBeNull();
  },
};

export const Full: Story = {
  args: { steps: Array.from({ length: 16 }, () => STEPS[2]) },
  play: async ({ canvas }) => {
    await expect(canvas.getByRole("button", { name: "Record keys" })).toBeDisabled();
    await expect(canvas.getAllByRole("button", { name: "Duplicate" })[0]).toBeDisabled();
  },
};
