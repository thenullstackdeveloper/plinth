import type { Meta, StoryObj } from "@storybook/react-vite";
import { expect, fn, mocked } from "storybook/test";

import { DEFAULT_EDITOR, widgetCardsIn } from "../../../e2e/fakeBackend";
import type { EditButton, EditWidget } from "../../adapters/panelApi";
import { NO_LOOK } from "../../look";
import { WidgetPanel } from "./WidgetPanel";

const [card] = widgetCardsIn("en");
const having = (its: Partial<EditWidget>, label = "CPU"): EditButton => ({
  ...DEFAULT_EDITOR.template.buttons[0],
  label,
  tap: null,
  shows: true,
  look: NO_LOOK,
  widget: { name: "performance-meter", look: "radar", params: { measure: "cpu" }, hideValue: false, ...its },
});

const meta = {
  title: "Components/WidgetPanel",
  component: WidgetPanel,
  parameters: { window: "settings" },
  args: { button: having({}), card, readOnly: false, onChange: fn() },
  // Alone in its window, whose colours and letters it takes.
  render: (args) => (
    <main className="settings-window">
      <WidgetPanel {...args} />
    </main>
  ),
} satisfies Meta<typeof WidgetPanel>;

export default meta;
type Story = StoryObj<typeof meta>;

/** What it measures, its looks and its number, which for the processor is always in percent. */
export const TheProcessor: Story = {
  play: async ({ canvas }) => {
    await expect(canvas.getByRole("combobox", { name: "Measures" })).toHaveValue("cpu");
    await expect(canvas.queryByRole("combobox", { name: "Number in" })).toBeNull();
    await expect(canvas.getByRole("button", { name: "Radar" })).toHaveAttribute("aria-pressed", "true");
    await expect(canvas.getByRole("checkbox")).toBeChecked();
  },
};

export const MemoryInGigabytes: Story = {
  args: { button: having({ look: "bar", params: { measure: "memory", unit: "gb" }, hideValue: true }, "RAM") },
  play: async ({ canvas }) => {
    await expect(canvas.getByRole("combobox", { name: "Number in" })).toHaveValue("gb");
    await expect(canvas.getByRole("button", { name: "Bar" })).toHaveAttribute("aria-pressed", "true");
    await expect(canvas.getByRole("checkbox")).not.toBeChecked();
  },
};

/** What the template does not say is as the widget comes. */
export const WithNothingSaid: Story = {
  args: { button: having({ look: null, params: {} }) },
  play: async ({ canvas }) => {
    await expect(canvas.getByRole("combobox", { name: "Measures" })).toHaveValue("cpu");
    await expect(canvas.getByRole("button", { name: "Radar" })).toHaveAttribute("aria-pressed", "true");
  },
};

/** The user has it off: it says so, and is changed all the same. */
export const Off: Story = {
  args: { card: { ...card, on: false } },
  play: async ({ canvas }) => {
    await expect(canvas.getByText(/\boff\b/)).toBeVisible();
    await expect(canvas.getByRole("combobox", { name: "Measures" })).toBeEnabled();
  },
};

export const ReadOnly: Story = {
  args: { readOnly: true },
  play: async ({ canvas }) => {
    for (const one of [...canvas.getAllByRole("button"), ...canvas.getAllByRole("combobox"), canvas.getByRole("checkbox")]) await expect(one).toBeDisabled();
  },
};

/** The name goes with what it measures while it is the one of Plinth. */
export const AnotherMeasureCallsOnChange: Story = {
  tags: ["!dev", "!autodocs"],
  play: async ({ args, canvas, userEvent }) => {
    await userEvent.selectOptions(canvas.getByRole("combobox", { name: "Measures" }), "memory");
    await userEvent.click(canvas.getByRole("button", { name: "Gauge" }));
    await userEvent.click(canvas.getByRole("checkbox"));
    const calls = mocked(args.onChange).mock.calls.map(([button]) => [button.label, button.widget]);
    const was = args.button.widget;
    await expect(calls).toEqual([
      ["RAM", { ...was, params: { measure: "memory" } }],
      ["CPU", { ...was, look: "gauge" }],
      ["CPU", { ...was, hideValue: true }],
    ]);
  },
};
