import type { Meta, StoryObj } from "@storybook/react-vite";
import { useState } from "react";
import { expect, fn, mocked } from "storybook/test";

import { NumberField, SelectField } from "./Fields";

const meta = {
  title: "Components/Fields",
  component: SelectField,
  parameters: { window: "settings" },
  args: {
    name: "Where to",
    value: "b",
    onPick: fn(),
    children: ["a", "b"].map((one) => <option key={one}>{one}</option>),
  },
  render: (args) => (
    <main className="settings-window">
      <SelectField {...args} />
    </main>
  ),
} satisfies Meta<typeof SelectField>;

export default meta;
type Story = StoryObj<typeof meta>;

export const Several: Story = {
  play: async ({ args, canvas, userEvent }) => {
    await userEvent.selectOptions(canvas.getByRole("combobox", { name: "Where to" }), "a");
    await expect(mocked(args.onPick).mock.calls).toEqual([["a"]]);
  },
};

const onNumber = fn();

/** It has the number it gives, as where it is used. */
function Kept() {
  const [value, setValue] = useState(200);
  const keep = (next: number) => {
    onNumber(next);
    setValue(next);
  };
  return <NumberField name="Milliseconds" value={value} least={1} most={3000} unit="ms" onNumber={keep} />;
}

export const ANumber: Story = {
  render: () => (
    <main className="settings-window">
      <Kept />
    </main>
  ),
  play: async ({ canvas, userEvent }) => {
    const field = canvas.getByRole("spinbutton", { name: "Milliseconds" });
    await userEvent.clear(field);
    await userEvent.type(field, "3001");
    await expect(onNumber.mock.calls.flat()).toEqual([3, 30, 300]);
    await userEvent.tab();
    await expect(field).toHaveValue(300);
  },
};
