import type { Meta, StoryObj } from "@storybook/react-vite";
import { expect, fn, mocked } from "storybook/test";

import { DEFAULT_EDITOR } from "../../../e2e/fakeBackend";
import type { EditAction } from "../../adapters/panelApi";
import { pressed } from "../../buttonAction";
import { PressMode, type PressModeProps } from "./PressMode";

const [MAP] = DEFAULT_EDITOR.template.buttons;
const RUN: EditAction = { kind: "repeat", keys: ["m"], everyMs: 120 };

const meta = {
  title: "Components/PressMode",
  component: PressMode,
  parameters: { window: "settings" },
  args: {
    button: MAP,
    gesture: "tap",
    action: { kind: "keys", keys: ["m"] },
    modes: ["once", "repeat", "hold", "loop"],
    as: (mode, every) => pressed("m", mode, every),
    first: 500,
    onChange: fn(),
  } as PressModeProps,
  render: (args) => (
    <main className="settings-window">
      <PressMode {...args} />
    </main>
  ),
} satisfies Meta<typeof PressMode>;

export default meta;
type Story = StoryObj<typeof meta>;

export const Once: Story = {
  play: async ({ args, canvas, userEvent }) => {
    await expect(canvas.getByText("It is pressed and let go.")).toBeVisible();
    await expect(canvas.queryByRole("spinbutton")).toBeNull();
    await userEvent.click(canvas.getByRole("button", { name: "Until another tap" }));
    await expect(mocked(args.onChange).mock.calls).toEqual([[{ kind: "hold", key: "m" }]]);
  },
};

export const WhileYouTouch: Story = {
  args: { action: RUN },
  play: async ({ args, canvas, userEvent }) => {
    const every = canvas.getByRole("spinbutton", { name: "Every how many milliseconds" });
    await expect(every).toHaveValue(120);
    // Less than the format takes is not put, and goes with the focus.
    await userEvent.clear(every);
    await userEvent.type(every, "9");
    await expect(args.onChange).not.toHaveBeenCalled();
    await userEvent.tab();
    await expect(every).toHaveValue(120);
    await userEvent.click(canvas.getByRole("button", { name: "On a loop" }));
    await expect(mocked(args.onChange).mock.calls[0][0]).toMatchObject({ kind: "loop", everyMs: 120 });
  },
};

export const WithAnotherHeld: Story = {
  args: { button: { ...MAP, longPress: { kind: "hold", key: "w" } } },
  play: async ({ canvas }) => {
    await expect(canvas.getByRole("button", { name: "On a loop" })).toHaveAttribute("aria-disabled", "true");
    await expect(canvas.getByText(/Another gesture of this button already holds/)).toBeVisible();
  },
};
