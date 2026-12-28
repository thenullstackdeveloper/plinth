import type { Meta, StoryObj } from "@storybook/react-vite";
import { expect, fireEvent, fn, within } from "storybook/test";

import type { ComponentDto } from "../adapters/panelApi";
import maxTheme from "../testing/fixtures/max-theme.json";
import { PanelFrame } from "../testing/PanelFrame";
import { PanelButton } from "./PageView";
import { PanelDialog } from "./PanelDialog";

/** A button of the dialog, as whoever asks gives it. */
const choice = (id: string, label: string): ComponentDto => ({
  id,
  label,
  actionKind: "app",
  appAction: null,
  enabled: true,
  row: 0,
  col: 0,
});

const pressed = fn();

const meta = {
  title: "Components/PanelDialog",
  component: PanelDialog,
  // A docs page with the description of the component and of each prop.
  tags: ["autodocs"],
  args: {
    title: "Start again?",
    text: "The counter goes back to zero.",
    onOutside: fn(),
    children: ["No", "Yes"].map((label) => (
      <PanelButton key={label} component={choice(label, label)} label={label} allowImage={false} onPress={() => pressed(label)} />
    )),
  },
  beforeEach: () => {
    pressed.mockClear();
  },
  decorators: [
    // In the app the panel is the window, so the fixed layer covers the
    // panel; here the frame of the window's size holds it.
    (Story) => (
      <div style={{ contain: "layout", width: "100%", height: "100%" }}>
        <Story />
      </div>
    ),
  ],
} satisfies Meta<typeof PanelDialog>;

export default meta;
type Story = StoryObj<typeof meta>;

/** Until the fade has run, so what is measured and what `axe` sees is the dialog at rest. */
async function atRest(canvasElement: HTMLElement): Promise<void> {
  await Promise.all(canvasElement.getAnimations({ subtree: true }).map((a) => a.finished));
}

/** Where `el` is, as plain numbers: a `DOMRect` has no own fields to compare. */
function placeOf(el: Element): { left: number; top: number; width: number; height: number } {
  const r = el.getBoundingClientRect();
  return { left: r.left, top: r.top, width: r.width, height: r.height };
}

/** `inner` is whole inside `outer`. */
async function expectInside(inner: Element, outer: Element): Promise<void> {
  const [i, o] = [inner.getBoundingClientRect(), outer.getBoundingClientRect()];
  await expect(i.left).toBeGreaterThanOrEqual(o.left);
  await expect(i.top).toBeGreaterThanOrEqual(o.top);
  await expect(i.right).toBeLessThanOrEqual(o.right);
  await expect(i.bottom).toBeLessThanOrEqual(o.bottom);
}

export const Default: Story = {
  name: "Default",
  play: async ({ canvas, canvasElement }) => {
    await atRest(canvasElement);
    const dialog = canvas.getByRole("alertdialog", { name: "Start again?" });
    await expect(dialog).toHaveAttribute("aria-modal", "true");
    await expect(dialog).toHaveAccessibleDescription("The counter goes back to zero.");
    // The buttons it is given, in their order.
    const buttons = within(dialog).getAllByRole("button");
    await expect(buttons.map((b) => b.textContent)).toEqual(["No", "Yes"]);
    // It does not take the focus: the panel never does.
    await expect(dialog.contains(document.activeElement)).toBe(false);
    // The layer covers the whole frame, over the template error card's layer.
    const layer = dialog.parentElement!;
    await expect(placeOf(layer)).toEqual(placeOf(layer.closest<HTMLElement>(".panel")!));
    await expect(getComputedStyle(layer).zIndex).toBe("2");
    // At least as large as a key of the panel: `size.button.min` 64px.
    for (const button of buttons) {
      await expectInside(button, dialog);
      const b = button.getBoundingClientRect();
      await expect(b.height).toBeGreaterThanOrEqual(64);
      await expect(b.width).toBeGreaterThanOrEqual(64);
    }
  },
};

export const MaxTheme: Story = {
  name: "Max theme",
  // The largest type, borders and padding a theme allows.
  decorators: [
    (Story) => (
      <PanelFrame theme={maxTheme}>
        <Story />
      </PanelFrame>
    ),
  ],
  play: async ({ canvas, canvasElement }) => {
    await atRest(canvasElement);
    const dialog = canvas.getByRole("alertdialog", { name: "Start again?" });
    const frame = dialog.closest<HTMLElement>(".panel")!;
    await expect([placeOf(frame).width, placeOf(frame).height]).toEqual([900, 300]);
    await expectInside(dialog, frame);
    for (const button of within(dialog).getAllByRole("button")) {
      await expectInside(button, dialog);
      const b = button.getBoundingClientRect();
      await expect(b.height).toBeGreaterThanOrEqual(96);
      await expect(b.width).toBeGreaterThanOrEqual(96);
    }
  },
};

export const LowWindow: Story = {
  name: "Low window",
  // Lower than the box with the max theme, so the text gives way, never the buttons.
  decorators: [
    (Story) => (
      <PanelFrame theme={maxTheme}>
        <div data-testid="low-window" style={{ contain: "layout", width: "100%", height: 216 }}>
          <Story />
        </div>
      </PanelFrame>
    ),
  ],
  play: async ({ canvas, canvasElement }) => {
    await atRest(canvasElement);
    const dialog = canvas.getByRole("alertdialog", { name: "Start again?" });
    await expectInside(dialog, canvas.getByTestId("low-window"));
    for (const button of within(dialog).getAllByRole("button")) {
      await expectInside(button, dialog);
      await expect(button.getBoundingClientRect().height).toBeGreaterThanOrEqual(96);
    }
  },
};

export const OnlyATouchOutsideAnswers: Story = {
  tags: ["!dev", "!autodocs"],
  play: async ({ args, canvas, canvasElement }) => {
    await atRest(canvasElement);
    const dialog = canvas.getByRole("alertdialog", { name: "Start again?" });
    const layer = dialog.parentElement!;
    const [box, all] = [dialog.getBoundingClientRect(), layer.getBoundingClientRect()];
    const outside = { clientX: all.left + 5, clientY: all.top + 5 };
    const inside = { clientX: box.left + box.width / 2, clientY: box.top + 5 };

    for (const pointerType of ["mouse", "touch"]) {
      const pointer = { pointerId: 1, button: 0, pointerType };
      // A lift alone is of a touch that was there before it.
      await fireEvent.pointerUp(layer, { ...pointer, ...outside });
      // Down on the box, and off it.
      await fireEvent.pointerDown(dialog, { ...pointer, ...inside });
      await fireEvent.pointerUp(layer, { ...pointer, ...outside });
      // Taken by the browser.
      await fireEvent.pointerDown(layer, { ...pointer, ...outside });
      await fireEvent.pointerCancel(layer, { ...pointer, ...outside });
      await fireEvent.pointerUp(layer, { ...pointer, ...outside });
      // Only a click, as a browser sends after a touch.
      await fireEvent.click(layer, outside);
      await expect(args.onOutside, pointerType).not.toHaveBeenCalled();
    }
    // A finger's lift reaches what it went down on, wherever it is: here, over the box.
    const finger = { pointerId: 2, button: 0, pointerType: "touch" };
    await fireEvent.pointerDown(layer, { ...finger, ...outside });
    await fireEvent.pointerUp(layer, { ...finger, ...inside });
    await expect(args.onOutside).not.toHaveBeenCalled();

    // Down and up outside, with a finger and with the mouse.
    await fireEvent.pointerDown(layer, { ...finger, ...outside });
    await fireEvent.pointerUp(layer, { ...finger, ...outside });
    await expect(args.onOutside).toHaveBeenCalledTimes(1);
    const mouse = { pointerId: 3, button: 0, pointerType: "mouse" };
    await fireEvent.pointerDown(layer, { ...mouse, ...outside });
    await fireEvent.pointerUp(layer, { ...mouse, ...outside });
    await expect(args.onOutside).toHaveBeenCalledTimes(2);
    await expect(pressed).not.toHaveBeenCalled();
  },
};
