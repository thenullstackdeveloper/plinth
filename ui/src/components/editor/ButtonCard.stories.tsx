import type { Meta, StoryObj } from "@storybook/react-vite";
import { expect, fn, mocked } from "storybook/test";

import { DEFAULT_EDITOR } from "../../../e2e/fakeBackend";
import type { EditAction, EditButton } from "../../adapters/panelApi";
import { ButtonCard } from "./ButtonCard";

const { template, images } = DEFAULT_EDITOR;
const [MAP] = template.buttons;
const doing = (tap: EditAction | null): EditButton => ({ ...MAP, tap });

const meta = {
  title: "Components/ButtonCard",
  component: ButtonCard,
  parameters: { window: "settings" },
  args: { template, button: MAP, image: images[0], readOnly: false, onChange: fn() },
  // Alone in its window, whose colours and letters it takes.
  render: (args) => (
    <main className="settings-window">
      <ButtonCard {...args} />
    </main>
  ),
} satisfies Meta<typeof ButtonCard>;

export default meta;
type Story = StoryObj<typeof meta>;

export const AKey: Story = {
  play: async ({ canvas }) => {
    await expect(canvas.getByRole("region", { name: "Map" })).toBeVisible();
    await expect(canvas.getByRole("button", { name: /^Press (a new|the) key/ })).toHaveTextContent("M");
  },
};

export const AHeldKey: Story = {
  args: { button: doing({ kind: "hold", key: "w" }) },
  play: async ({ canvas }) => {
    await expect(canvas.getByText("W · until another tap")).toBeVisible();
  },
};

export const AMacro: Story = {
  args: {
    button: doing({
      kind: "steps",
      steps: [
        { kind: "keys", keys: ["shift+m"], holdMs: 800 },
        { kind: "wait", ms: 200 },
        { kind: "keys", keys: ["c"], holdMs: null },
      ],
    }),
  },
  play: async ({ canvas }) => {
    await expect(canvas.getByText("3 steps: Shift + M for 800 ms → wait 200 ms → C")).toBeVisible();
    await expect(canvas.queryByRole("button")).toBeNull();
  },
};

export const ReadOnly: Story = { args: { readOnly: true } };

const RUN: EditAction = {
  kind: "loop",
  steps: [{ kind: "keys", keys: ["f"], holdMs: null }],
  asKeys: true,
  everyMs: 1500,
};

export const AnotherKeyKeepsHowItIsPressed: Story = {
  tags: ["!dev", "!autodocs"],
  args: { button: doing(RUN) },
  play: async ({ args, canvas, userEvent }) => {
    await userEvent.click(canvas.getByRole("button", { name: /^Press (a new|the) key/ }));
    await userEvent.keyboard("[KeyG]");
    await expect(mocked(args.onChange).mock.calls).toEqual([
      [doing({ ...RUN, steps: [{ kind: "keys", keys: ["g"], holdMs: null }] })],
    ]);
  },
};
