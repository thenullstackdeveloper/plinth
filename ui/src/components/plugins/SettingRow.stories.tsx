import type { Meta, StoryObj } from "@storybook/react-vite";
import { useState } from "react";
import { expect, fn, mocked } from "storybook/test";

import type { PluginSetting, PluginValue } from "../../adapters/panelApi";
import plugins from "../../testing/fixtures/plugins.json";
import { SettingRow } from "./SettingRow";

/** The warning of the processor, as Performance Meter comes. */
const WARNING = plugins.asItComes.en.settings[0] as PluginSetting;
const NAME = WARNING.label;

const meta = {
  title: "Components/SettingRow",
  component: SettingRow,
  parameters: { window: "settings" },
  args: { setting: WARNING, limits: { min: 10, max: 79 }, onChange: fn() },
  // It has the value it gives, as where it is used.
  render: function Kept(args) {
    const [value, setValue] = useState(args.setting.value);
    const change = (next: PluginValue | null, keep: boolean) => {
      args.onChange(next, keep);
      setValue(next ?? args.setting.back);
    };
    return (
      <main className="settings-window">
        <div className="plugin__settings">
          <SettingRow {...args} setting={{ ...args.setting, value }} onChange={change} />
        </div>
      </main>
    );
  },
} satisfies Meta<typeof SettingRow>;

export default meta;
type Story = StoryObj<typeof meta>;

export const ANumber: Story = {
  name: "A number",
  play: async ({ args, canvas, userEvent }) => {
    const field = canvas.getByRole("spinbutton", { name: NAME });
    await userEvent.click(canvas.getByRole("button", { name: `“${NAME}” up` }));
    await expect(field).toHaveValue("71");
    await expect(field).toHaveAttribute("aria-valuetext", "71%");
    // With the keyboard, on the number itself.
    await userEvent.click(field);
    await userEvent.keyboard("{ArrowDown}{ArrowDown}");
    await expect(field).toHaveValue("69");
    // Left as it was.
    await userEvent.type(field, "5{Escape}");
    await expect(field).toHaveValue("69");
    const kept = mocked(args.onChange).mock.calls.filter(([, keep]) => keep);
    await expect(kept).toEqual([[71, true], [70, true], [69, true]]);
  },
};

/** Who presses it with a screen reader has neither a mouse nor a key down. */
export const PressedByItself: Story = {
  tags: ["!dev", "!autodocs"],
  play: async ({ args, canvas }) => {
    canvas.getByRole("button", { name: `“${NAME}” up` }).click();
    await expect(canvas.getByRole("spinbutton")).toHaveValue("70");
    await expect(mocked(args.onChange).mock.calls).toEqual([[71, false], [71, true]]);
  },
};

/** What was being written is what a button starts from, and is not sent apart. */
export const WrittenAndPressed: Story = {
  tags: ["!dev", "!autodocs"],
  play: async ({ args, canvas, userEvent }) => {
    const field = canvas.getByRole("spinbutton");
    await userEvent.clear(field);
    await userEvent.type(field, "40");
    await userEvent.click(canvas.getByRole("button", { name: `“${NAME}” up` }));
    await expect(field).toHaveValue("41");
    await expect(mocked(args.onChange).mock.calls).toEqual([[41, false], [41, true]]);
  },
};

export const AtItsEnd: Story = {
  name: "At its end",
  args: { setting: { ...WARNING, value: 79, from: "user" } },
  play: async ({ args, canvas, userEvent }) => {
    const more = canvas.getByRole("button", { name: `“${NAME}” up` });
    await expect(more).toHaveAttribute("aria-disabled", "true");
    await userEvent.click(more);
    await expect(mocked(args.onChange)).not.toHaveBeenCalled();
    await userEvent.click(canvas.getByRole("button", { name: "Back to 70" }));
    await expect(mocked(args.onChange).mock.calls).toEqual([[null, true]]);
    await expect(canvas.getByRole("spinbutton")).toHaveFocus();
  },
};

/** Only a file written by hand has both of the user crossed. */
export const YoursMoved: Story = {
  name: "Yours, moved",
  args: { setting: { ...WARNING, value: 79, from: "user", moved: true } },
  play: async ({ canvas }) => {
    await expect(canvas.getByRole("spinbutton")).toHaveAccessibleDescription(/^Yours Moved so that/);
  },
};

export const OnOrOff: Story = {
  name: "On or off",
  args: { setting: { id: "glow", label: "Glow", kind: "flag", value: false, from: "user", fromTitle: null, back: true, moved: false } },
  play: async ({ args, canvas, userEvent }) => {
    await userEvent.click(canvas.getByRole("checkbox", { name: "Glow" }));
    await expect(mocked(args.onChange).mock.calls).toEqual([[true, true]]);
    await expect(canvas.getByRole("button", { name: "Back to On" })).toBeVisible();
  },
};

export const AChoice: Story = {
  name: "A choice",
  args: {
    setting: {
      id: "unit", label: "Unit", kind: "choice", value: "gb", from: "user", fromTitle: null, back: "percent", moved: false,
      of: [{ id: "percent", label: "Percent" }, { id: "gb", label: "GB" }],
    },
  },
  play: async ({ args, canvas, userEvent }) => {
    await expect(canvas.getByRole("button", { name: "Back to Percent" })).toBeVisible();
    await userEvent.selectOptions(canvas.getByRole("combobox", { name: "Unit" }), "percent");
    await expect(mocked(args.onChange).mock.calls).toEqual([["percent", true]]);
  },
};
