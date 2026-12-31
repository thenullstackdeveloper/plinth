import type { Meta, StoryObj } from "@storybook/react-vite";
import { useState } from "react";
import { expect, fn, mocked } from "storybook/test";

import { DEFAULT_EDITOR } from "../../../e2e/fakeBackend";
import { ThemeChoice, type ThemeChoiceProps } from "./ThemeChoice";

const { themes } = DEFAULT_EDITOR;

/** The themes with the one that is chosen, as the draft keeps it. */
function Kept(props: ThemeChoiceProps) {
  const [chosen, setChosen] = useState(props.chosen);
  return (
    <ThemeChoice
      {...props}
      chosen={chosen}
      onChoose={(name) => {
        setChosen(name);
        props.onChoose(name);
      }}
    />
  );
}

const meta = {
  title: "Components/ThemeChoice",
  component: ThemeChoice,
  parameters: { window: "settings" },
  args: { themes, chosen: "arte", onChoose: fn() },
  render: (args) => (
    <main className="settings-window">
      <Kept {...args} />
    </main>
  ),
} satisfies Meta<typeof ThemeChoice>;

export default meta;
type Story = StoryObj<typeof meta>;

/** Each one is called by its name, and only the one it is on is reached with Tab. */
export const OnATheme: Story = {
  name: "On a theme",
  play: async ({ canvas }) => {
    await expect(await canvas.findByRole("radiogroup", { name: "Theme" })).toBeVisible();
    const all = canvas.getAllByRole("radio");
    await expect(all).toHaveLength(6);
    await expect(canvas.getByRole("radio", { checked: true })).toHaveAccessibleName("Art");
    await expect(new Set(all.map((one) => one.textContent)).size).toBe(6);
  },
};

/** A new one of Plinth is there as soon as it is in its catalog, by the name it has there until it is given another. */
export const ANewTheme: Story = {
  args: { themes: [...themes, { ...themes[1], name: "ember" }], chosen: "ember" },
  play: async ({ canvas }) => {
    await expect(await canvas.findAllByRole("radio")).toHaveLength(7);
    await expect(canvas.getByRole("radio", { checked: true })).toHaveAccessibleName(/ember/i);
  },
};

export const ReadOnly: Story = {
  args: { disabled: true },
  play: async ({ canvas }) => {
    for (const one of await canvas.findAllByRole("radio")) await expect(one).toBeDisabled();
    await expect(canvas.getByRole("radio", { checked: true })).toHaveAccessibleName("Art");
  },
};

export const EachOneIsChosen: Story = {
  tags: ["!dev", "!autodocs"],
  play: async ({ args, canvas, userEvent }) => {
    const names = themes.map(({ name }) => name);
    for (const one of await canvas.findAllByRole("radio")) await userEvent.click(one);
    await userEvent.click(canvas.getAllByRole("radio")[5]);
    // The one it is on is nothing new.
    await expect(mocked(args.onChoose).mock.calls.map(([name]) => name)).toEqual(names);
    await expect(canvas.getAllByRole("radio")[5]).toBeChecked();
  },
};
