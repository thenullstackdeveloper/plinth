import type { Meta, StoryObj } from "@storybook/react-vite";
import { expect, fn, within } from "storybook/test";

import maxTheme from "../testing/fixtures/max-theme.json";
import { PanelFrame } from "../testing/PanelFrame";
import { QuitDialog } from "./QuitDialog";

const meta = {
  title: "Components/QuitDialog",
  component: QuitDialog,
  // A docs page with the description of the component and of each prop.
  tags: ["autodocs"],
  args: { onConfirm: fn(), onCancel: fn() },
  decorators: [
    // In the app the panel is the window, so the fixed layer covers the
    // panel; here the frame of the window's size holds it.
    (Story) => (
      <div style={{ contain: "layout", width: "100%", height: "100%" }}>
        <Story />
      </div>
    ),
  ],
} satisfies Meta<typeof QuitDialog>;

export default meta;
type Story = StoryObj<typeof meta>;

/** Until the fade has run, so what is measured and what `axe` sees is the dialog at rest. */
async function atRest(canvasElement: HTMLElement): Promise<void> {
  await Promise.all(canvasElement.getAnimations({ subtree: true }).map((a) => a.finished));
}

/** The theme's `size.button.min` on `el`, in px: the smallest a key of the panel is. */
function buttonMin(el: HTMLElement): number {
  return parseFloat(getComputedStyle(el).getPropertyValue("--plinth-size-button-min"));
}

/** Where `el` is, as plain numbers: a `DOMRect` has no own fields to compare. */
function placeOf(el: Element): { left: number; top: number; width: number; height: number } {
  const r = el.getBoundingClientRect();
  return { left: r.left, top: r.top, width: r.width, height: r.height };
}

/** The colours Chromium paints `el` with. */
function coloursOf(el: HTMLElement): { background: string; text: string } {
  const style = getComputedStyle(el);
  return { background: style.backgroundColor, text: style.color };
}

export const Default: Story = {
  name: "Default",
  play: async ({ canvas, canvasElement }) => {
    await atRest(canvasElement);
    const dialog = canvas.getByRole("alertdialog", { name: "Quit Plinth?" });
    await expect(dialog).toHaveAttribute("aria-modal", "true");
    await expect(dialog).toHaveAccessibleDescription("The panel closes and stops sending keys.");
    // Cancel first, then Quit.
    const buttons = within(dialog).getAllByRole("button");
    await expect(buttons.map((b) => b.textContent)).toEqual(["Cancel", "Quit"]);
    // It does not take the focus: the panel never does.
    await expect(dialog.contains(document.activeElement)).toBe(false);
    // The box reads on the panel's tokens, as the template error card:
    // `color.sidebar.background` #191b26 and `color.button.text.rest` #e6e8f0.
    await expect(coloursOf(dialog)).toEqual({ background: "rgb(25, 27, 38)", text: "rgb(230, 232, 240)" });
    // Quit keeps its fixed `color.quit.*` colours, #b23a48 and #ffffff.
    await expect(coloursOf(buttons[1])).toEqual({ background: "rgb(178, 58, 72)", text: "rgb(255, 255, 255)" });
    // The layer covers the whole frame, over the template error card's layer.
    const layer = dialog.parentElement!;
    await expect(placeOf(layer)).toEqual(placeOf(layer.closest<HTMLElement>(".panel")!));
    await expect(getComputedStyle(layer).zIndex).toBe("2");
    // At least as large as a key of the panel: `size.button.min` 64px.
    await expect(buttonMin(dialog)).toBe(64);
    for (const button of buttons) {
      const b = button.getBoundingClientRect();
      await expect(b.height).toBeGreaterThanOrEqual(64);
      await expect(b.width).toBeGreaterThanOrEqual(64);
    }
  },
};

export const InSpanish: Story = {
  name: "In Spanish",
  parameters: { language: "es" },
  play: async ({ canvas, canvasElement }) => {
    await atRest(canvasElement);
    const dialog = canvas.getByRole("alertdialog", { name: "¿Salir de Plinth?" });
    await expect(dialog).toHaveAccessibleDescription("El panel se cierra y deja de enviar teclas.");
    await expect(within(dialog).getAllByRole("button").map((b) => b.textContent)).toEqual(["Cancelar", "Salir"]);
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
    const dialog = canvas.getByRole("alertdialog", { name: "Quit Plinth?" });
    // The innermost frame, the one with the max theme: 900×300.
    const frame = dialog.closest<HTMLElement>(".panel")!.getBoundingClientRect();
    await expect([frame.width, frame.height]).toEqual([900, 300]);
    // The box stays inside the window: if it must, the text is cut, never the buttons.
    const box = dialog.getBoundingClientRect();
    await expect(box.top).toBeGreaterThanOrEqual(frame.top);
    await expect(box.bottom).toBeLessThanOrEqual(frame.bottom);
    await expect(buttonMin(dialog)).toBe(96);
    for (const button of within(dialog).getAllByRole("button")) {
      const b = button.getBoundingClientRect();
      await expect(b.left).toBeGreaterThanOrEqual(frame.left);
      await expect(b.top).toBeGreaterThanOrEqual(frame.top);
      await expect(b.right).toBeLessThanOrEqual(frame.right);
      await expect(b.bottom).toBeLessThanOrEqual(frame.bottom);
      await expect(b.height).toBeGreaterThanOrEqual(96);
      await expect(b.width).toBeGreaterThanOrEqual(96);
    }
  },
};

export const LowWindow: Story = {
  name: "Low window",
  // A window lower than the box with the max theme: 216px, so something has to give. The box
  // keeps its padding of 24px (`size.sidebar.padding` at its maximum) above and below the
  // buttons, whatever the window, and the text is what gives way.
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
    const dialog = canvas.getByRole("alertdialog", { name: "Quit Plinth?" });
    const frame = canvas.getByTestId("low-window").getBoundingClientRect();
    await expect(frame.height).toBe(216);
    // The box stays inside the window, and the text gives way, never the buttons.
    const box = dialog.getBoundingClientRect();
    await expect(box.top).toBeGreaterThanOrEqual(frame.top);
    await expect(box.bottom).toBeLessThanOrEqual(frame.bottom);
    for (const button of within(dialog).getAllByRole("button")) {
      const b = button.getBoundingClientRect();
      // Whole, inside the box: not cut by it.
      await expect(b.top).toBeGreaterThanOrEqual(box.top);
      await expect(b.bottom).toBeLessThanOrEqual(box.bottom);
      await expect(b.height).toBeGreaterThanOrEqual(96);
    }
  },
};
