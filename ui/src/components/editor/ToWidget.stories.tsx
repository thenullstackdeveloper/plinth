import type { Meta, StoryObj } from "@storybook/react-vite";
import { expect, fn } from "storybook/test";

import { DEFAULT_EDITOR } from "../../../e2e/fakeBackend";
import type { EditButton, EditFace } from "../../adapters/panelApi";
import { NO_LOOK } from "../../look";
import { ToWidget } from "./ToWidget";

/** A text of the load of the processor, with `its`. */
const having = (its: Partial<EditButton>): EditButton => ({
  ...DEFAULT_EDITOR.template.buttons[0],
  label: "CPU {value}%",
  shows: true,
  reads: { measure: "cpu", unit: "percent" },
  faces: [],
  look: NO_LOOK,
  ...its,
});
const past = (its: Partial<EditFace>): EditFace => ({ value: "above 80", label: null, labelLanguage: null, tap: null, look: NO_LOOK, ...its });
const KEYS = { kind: "keys" as const, keys: ["h"] };

const meta = {
  title: "Components/ToWidget",
  component: ToWidget,
  parameters: { window: "settings" },
  args: { button: having({}), readOnly: false, onConvert: fn() },
  // Alone in its window, whose colours and letters it takes.
  render: (args) => (
    <main className="settings-window">
      <ToWidget {...args} />
    </main>
  ),
} satisfies Meta<typeof ToWidget>;

export default meta;
type Story = StoryObj<typeof meta>;

/** All that a widget does not take, and what it no longer does. */
export const AllThatGoes: Story = {
  args: {
    button: having({
      look: { ...NO_LOOK, icon: { kind: "named", name: "lucide:cpu" }, sublabel: "now" },
      faces: [past({ label: "HOT {value}%", tap: KEYS, look: { ...NO_LOOK, tone: "danger" } })],
    }),
  },
  play: async ({ args, canvas, userEvent }) => {
    await expect(canvas.getByText(/It loses: its second text, its icon, how it looks past a limit\./)).toBeVisible();
    await expect(canvas.getByText(/no longer says another text or sends other keys/)).toBeVisible();
    await userEvent.click(canvas.getByRole("button", { name: "Turn it into a widget" }));
    await expect(args.onConvert).toHaveBeenCalledOnce();
  },
};

/** One that loses nothing says only what it can be. */
export const NothingToLose: Story = {
  play: async ({ canvas }) => {
    await expect(canvas.queryByText(/loses|no longer/)).toBeNull();
    await expect(canvas.getByRole("button")).toHaveAccessibleDescription("It can be a widget, with a drawing of the value.");
  },
};

/** Past a limit it only said another text: how it looks is not said, for it was the same. */
export const AnotherText: Story = {
  args: { button: having({ faces: [past({ label: "HOT {value}%" })] }) },
  play: async ({ canvas }) => {
    await expect(canvas.getByText(/Past a limit it no longer says another text\.$/)).toBeVisible();
    await expect(canvas.queryByText(/loses|keys/)).toBeNull();
  },
};

/** It was read every ten seconds, or twice each one: a widget is read every two. */
export const ItsOwnPace: Story = {
  args: { button: having({ reads: { measure: "cpu", unit: "percent", ownPace: true } }) },
  play: async ({ canvas }) => {
    await expect(canvas.getByRole("button")).toHaveAccessibleDescription(
      "It can be a widget, with a drawing of the value. It will be read every 2 seconds, and no longer at its own pace.",
    );
  },
};

export const OtherKeys: Story = {
  args: { button: having({ faces: [past({ tap: KEYS })] }), readOnly: true },
  play: async ({ canvas }) => {
    await expect(canvas.getByText(/Past a limit it no longer sends other keys\.$/)).toBeVisible();
    await expect(canvas.queryByText(/loses|text/)).toBeNull();
    await expect(canvas.getByRole("button")).toBeDisabled();
  },
};
