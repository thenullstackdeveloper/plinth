import type { Meta, StoryObj } from "@storybook/react-vite";
import { expect, waitFor } from "storybook/test";

import { CPU_46, CPU_74, CPU_91, dotsIn, isRed, turnIn, UNREAD } from "../../e2e/radar";
import defaultTheme from "../testing/fixtures/themes/default.json";
import { themeStyle } from "../theme";
import { WidgetCell } from "./WidgetCell";

/** The drawings Plinth brings, the same files the program reads, each loaded by the story that shows it. */
const drawings = import.meta.glob<string>("../../../plugins/*/looks/*.svg", { query: "?raw", import: "default" });

/** The drawing called `name`, `performance-meter/radar`, or none. */
async function drawingOf(name: string): Promise<string> {
  const [plugin, look] = name.split("/");
  return (await drawings[`../../../plugins/${plugin}/looks/${look}.svg`]?.()) ?? "";
}

// What a key with a widget shows, one story for each thing it may say. The colours of the key are those Rust sends in
// its `style`: the tone `danger` in the alarm. A line comment, not a doc comment: the docs page takes its description
// from the component's own.
const meta = {
  title: "Components/WidgetCell",
  component: WidgetCell,
  tags: ["autodocs"],
  args: { widget: CPU_46, look: "", label: "CPU", hideLabel: false, motion: "full" },
  argTypes: { widget: { table: { type: { summary: "WidgetDto" } } } },
  loaders: [async ({ args }) => ({ look: await drawingOf(args.widget?.look ?? "") })],
  render: (args, { loaded }) => <WidgetCell {...args} look={(loaded as { look: string }).look} />,
  decorators: [
    // A key of a panel of 1920 by 480 that fills the screen, as `PanelButton` draws it.
    (Story, { args }) => (
      <div className="page-slide" style={{ margin: 16 }}>
        <div data-mode="fill" style={{ display: "grid", width: 216, height: 107 }}>
          <div
            className="plinth-button"
            data-testid="key"
            style={args.widget.level === "alarm" ? themeStyle(defaultTheme.tones.danger) : undefined}
          >
            <Story />
          </div>
        </div>
      </div>
    ),
  ],
} satisfies Meta<typeof WidgetCell>;

export default meta;
type Story = StoryObj<typeof meta>;

/** Waits until the dots that are seen in `key` are the first `count`, and gives them all. */
async function seen(key: HTMLElement, count: number) {
  await waitFor(() =>
    expect(dotsIn(key)?.map((dot) => dot.seen)).toEqual(Array.from({ length: 10 }, (_, i) => (i < count ? "yes" : "no"))),
  );
  return dotsIn(key) ?? [];
}

export const Radar: Story = {
  name: "Radar",
  play: async ({ canvas }) => {
    const key = canvas.getByTestId("key");
    const dots = await seen(key, 4);
    await expect(dots.slice(0, 4).filter(({ colour }) => isRed(colour))).toEqual([]);
    await expect(key.innerText).toMatch(/46\s?%/);
    await expect(key.innerText).toContain("CPU");
  },
};

export const Warning: Story = {
  name: "Warning",
  args: { widget: CPU_74 },
  play: async ({ canvas }) => {
    const dots = await seen(canvas.getByTestId("key"), 7);
    await expect(dots.slice(0, 7).map(({ colour }) => isRed(colour))).toEqual([false, false, false, false, false, false, true]);
  },
};

export const Alarm: Story = {
  name: "Alarm",
  args: { widget: CPU_91 },
  play: async ({ canvas }) => {
    const dots = await seen(canvas.getByTestId("key"), 9);
    await expect(dots.slice(0, 9).filter(({ colour }) => !isRed(colour))).toEqual([]);
  },
};

export const NoReading: Story = {
  name: "No reading",
  args: { widget: UNREAD },
  play: async ({ canvas }) => {
    const key = canvas.getByTestId("key");
    await seen(key, 0);
    await expect(key.innerText).toContain("\u2013");
    await expect(key.innerText).not.toMatch(/\d/);
  },
};

export const TurnsAsItIsTold: Story = {
  tags: ["!dev", "!autodocs"],
  // Another time than its own, which a drawing with its time written in it would not take.
  args: { widget: { ...CPU_46, parts: { ...CPU_46.parts, turn: "8000ms" } } },
  play: async ({ canvas }) => {
    const turn = turnIn(canvas.getByTestId("key"));
    await expect(turn).toMatchObject({ duration: 8000, iterations: Infinity, state: "running" });
  },
};

export const NameHidden: Story = {
  tags: ["!dev", "!autodocs"],
  args: { hideLabel: true },
  play: async ({ canvas }) => {
    const key = canvas.getByTestId("key");
    await seen(key, 4);
    // Out of sight, and still there for the name of the button.
    await expect(canvas.getByText("CPU")).toHaveClass("plinth-visually-hidden");
    await expect(key.innerText).toMatch(/46\s?%/);
  },
};

export const ValueHidden: Story = {
  tags: ["!dev", "!autodocs"],
  args: { widget: { ...CPU_46, hideValue: true } },
  play: async ({ canvas }) => {
    const key = canvas.getByTestId("key");
    await seen(key, 4);
    await expect(canvas.getByText("CPU")).toBeVisible();
    // Kept for who cannot see the drawing, if at all.
    for (const each of canvas.queryAllByText(/46/)) await expect(each).toHaveClass("plinth-visually-hidden");
  },
};
