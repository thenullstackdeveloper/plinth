import type { Meta, StoryObj } from "@storybook/react-vite";
import { expect, fn, waitFor, within } from "storybook/test";

import type { Display } from "../adapters/panelApi";
import { DisplayMap } from "./DisplayMap";

const DISPLAY1: Display = {
  id: "\\\\.\\DISPLAY1",
  name: "DISPLAY1",
  x: 0,
  y: 0,
  width: 2560,
  height: 1440,
  scale: 1,
  primary: true,
};
const DISPLAY2: Display = {
  id: "\\\\.\\DISPLAY2",
  name: "DISPLAY2",
  x: 2560,
  y: 0,
  width: 1920,
  height: 1080,
  scale: 1,
  primary: false,
};

/** A very wide main display, one above it and a low touch screen under it, as the system lists them. */
const threeDisplays: Display[] = [
  { ...DISPLAY1, width: 5120 },
  { ...DISPLAY2, id: "\\\\.\\DISPLAY6", name: "DISPLAY6", x: 0, y: -1080 },
  { ...DISPLAY2, x: 1528, y: 1440, height: 480 },
];

const meta = {
  title: "Views/DisplayMap",
  component: DisplayMap,
  // In the window it is drawn in, with its colours and its text sizes.
  parameters: { window: "settings" },
  args: { displays: [DISPLAY1, DISPLAY2], chosen: 0, fullScreen: false, onPick: fn() },
  decorators: [
    (Story) => (
      <main className="settings-window">
        <div className="settings-window__map">
          <Story />
        </div>
      </main>
    ),
  ],
} satisfies Meta<typeof DisplayMap>;

export default meta;
type Story = StoryObj<typeof meta>;

/** The drawing of the display `radio` chooses: its label, which is what is pressed. */
function drawing(radio: HTMLElement): HTMLElement {
  return radio.closest("label")!;
}

/** Where the drawing of `radio` is. */
function placeOf(radio: HTMLElement): DOMRect {
  return drawing(radio).getBoundingClientRect();
}

/** What is drawn inside `label` with the shape of the panel's window, 900 × 300. */
function windowsIn(label: HTMLElement): Element[] {
  return [...label.querySelectorAll("*:not(input)")].filter((element) => {
    const { width, height } = element.getBoundingClientRect();
    return element.textContent === "" && height > 0 && width / height > 2.4 && width / height < 3.6;
  });
}

export const TwoDisplays: Story = {
  name: "Two displays",
  play: async ({ canvas }) => {
    const group = canvas.getByRole("group", { name: "Where the panel goes" });
    // Each one with its resolution, and the main one told apart.
    const main = within(group).getByRole("radio", { name: "DISPLAY1, 2560 × 1440, main display" });
    const second = within(group).getByRole("radio", { name: "DISPLAY2, 1920 × 1080" });
    await expect(within(group).getAllByRole("radio")).toHaveLength(2);
    await expect(group).toHaveTextContent("2560 × 1440");
    await expect(group).toHaveTextContent("1920 × 1080");
    await expect(main).toBeChecked();
    await expect(second).not.toBeChecked();
    // Drawn as they are on the desk: side by side, each with its shape, the first one larger.
    const [left, right] = [placeOf(main), placeOf(second)];
    await expect(left.right).toBeLessThanOrEqual(right.left);
    await expect(Math.abs(left.width / left.height - 16 / 9)).toBeLessThan(0.15);
    await expect(Math.abs(right.width / right.height - 16 / 9)).toBeLessThan(0.15);
    await expect(left.width).toBeGreaterThan(right.width);
  },
};

export const ThreeDisplays: Story = {
  name: "Three displays",
  args: { displays: threeDisplays, chosen: 2, fullScreen: true },
  play: async ({ canvas }) => {
    const main = placeOf(canvas.getByRole("radio", { name: "DISPLAY1, 5120 × 1440, main display" }));
    const above = placeOf(canvas.getByRole("radio", { name: "DISPLAY6, 1920 × 1080" }));
    const touch = placeOf(canvas.getByRole("radio", { name: "DISPLAY2, 1920 × 480" }));
    await expect(above.bottom).toBeLessThanOrEqual(main.top);
    await expect(main.bottom).toBeLessThanOrEqual(touch.top);
    await expect(touch.left).toBeGreaterThan(main.left);
    await expect(touch.right).toBeLessThan(main.right);
  },
};

export const TheChosenOneStandsOut: Story = {
  tags: ["!dev", "!autodocs"],
  args: { chosen: 1, fullScreen: true },
  play: async ({ canvas }) => {
    const chosen = drawing(canvas.getByRole("radio", { name: "DISPLAY2, 1920 × 1080" }));
    const other = drawing(canvas.getByRole("radio", { name: "DISPLAY1, 2560 × 1440, main display" }));
    // `color.surface.accent` with `color.text.on-accent`.
    await waitFor(() => expect(getComputedStyle(chosen).backgroundColor).toBe("rgb(224, 176, 92)"));
    await expect(getComputedStyle(chosen).color).toBe("rgb(21, 22, 30)");
    await expect(getComputedStyle(other).backgroundColor).not.toBe("rgb(224, 176, 92)");
  },
};

export const NoneIsChosen: Story = {
  tags: ["!dev", "!autodocs"],
  args: { chosen: null },
  play: async ({ canvas }) => {
    for (const radio of canvas.getAllByRole("radio")) {
      await expect(radio).not.toBeChecked();
      await expect(windowsIn(drawing(radio))).toHaveLength(0);
    }
  },
};

export const TheWindowIsDrawnInside: Story = {
  name: "Window",
  args: { chosen: 1 },
  play: async ({ canvas }) => {
    const chosen = drawing(canvas.getByRole("radio", { name: "DISPLAY2, 1920 × 1080" }));
    const other = drawing(canvas.getByRole("radio", { name: "DISPLAY1, 2560 × 1440, main display" }));
    const [panel] = windowsIn(chosen);
    await expect(panel).toBeDefined();
    const [inside, outside] = [panel.getBoundingClientRect(), chosen.getBoundingClientRect()];
    await expect(inside.left).toBeGreaterThanOrEqual(outside.left);
    await expect(inside.right).toBeLessThanOrEqual(outside.right);
    await expect(inside.top).toBeGreaterThanOrEqual(outside.top);
    await expect(inside.bottom).toBeLessThanOrEqual(outside.bottom);
    await expect(windowsIn(other)).toHaveLength(0);
  },
};

export const FullScreenDrawsNoWindow: Story = {
  name: "Full screen",
  args: { chosen: 1, fullScreen: true },
  play: async ({ canvas }) => {
    await expect(windowsIn(drawing(canvas.getByRole("radio", { name: "DISPLAY2, 1920 × 1080" })))).toHaveLength(0);
  },
};

export const PressingADrawingPicksIt: Story = {
  tags: ["!dev", "!autodocs"],
  play: async ({ canvas, args, userEvent }) => {
    await userEvent.click(drawing(canvas.getByRole("radio", { name: "DISPLAY2, 1920 × 1080" })));
    // By its place in the list, as `chosen` is.
    await expect(args.onPick).toHaveBeenCalledTimes(1);
    await expect(args.onPick).toHaveBeenCalledWith(1);
  },
};

export const ATinyDisplayCanBePressed: Story = {
  tags: ["!dev", "!autodocs"],
  args: { displays: [{ ...DISPLAY1, width: 5120 }, { ...DISPLAY2, x: 5120, width: 100, height: 60 }] },
  play: async ({ canvas, args, userEvent }) => {
    const tiny = canvas.getByRole("radio", { name: "DISPLAY2, 100 × 60" });
    await expect(placeOf(tiny).width).toBeGreaterThanOrEqual(24);
    await expect(placeOf(tiny).height).toBeGreaterThanOrEqual(24);
    await userEvent.click(drawing(tiny));
    await expect(args.onPick).toHaveBeenCalledWith(1);
  },
};

export const AnUnnamedDisplayIsDisabled: Story = {
  name: "Without a name",
  args: { displays: [DISPLAY1, { ...DISPLAY2, id: null, name: "Display 2" }] },
  play: async ({ canvas }) => {
    await expect(canvas.getByRole("radio", { name: "Display 2, 1920 × 1080" })).toBeDisabled();
    await expect(canvas.getByRole("radio", { name: "DISPLAY1, 2560 × 1440, main display" })).toBeEnabled();
  },
};

export const AnUnnamedMainDisplayTakesTheWindow: Story = {
  tags: ["!dev", "!autodocs"],
  args: { displays: [{ ...DISPLAY1, id: null, name: "Display 1" }, DISPLAY2], chosen: 1 },
  play: async ({ canvas, args, userEvent }) => {
    // The window on the main display is saved without naming it.
    const main = canvas.getByRole("radio", { name: "Display 1, 2560 × 1440, main display" });
    await expect(main).toBeEnabled();
    await userEvent.click(drawing(main));
    await expect(args.onPick).toHaveBeenCalledWith(0);
  },
};

export const AnUnnamedMainDisplayIsNotFullScreen: Story = {
  tags: ["!dev", "!autodocs"],
  args: { displays: [{ ...DISPLAY1, id: null, name: "Display 1" }, DISPLAY2], chosen: 1, fullScreen: true },
  play: async ({ canvas }) => {
    await expect(canvas.getByRole("radio", { name: "Display 1, 2560 × 1440, main display" })).toBeDisabled();
  },
};
