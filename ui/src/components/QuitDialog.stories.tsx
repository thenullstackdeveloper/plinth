import type { Meta, StoryObj } from "@storybook/react-vite";
import { expect, fn, within } from "storybook/test";

import maxTheme from "../testing/fixtures/max-theme.json";
import neon from "../testing/fixtures/themes/neon.json";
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

/** The texts of `dialog` that are not whole on screen. */
function cutIn(dialog: HTMLElement): string[] {
  return [...dialog.querySelectorAll<HTMLElement>("*")]
    .filter((el) => [...el.childNodes].some((node) => node.nodeType === Node.TEXT_NODE && node.textContent?.trim() !== ""))
    .filter((el) => {
      // The box of all its letters, also of those that dots take the place of.
      const range = document.createRange();
      range.selectNodeContents(el);
      const letters = range.getBoundingClientRect();
      // The letters of some fonts, as those of Segoe UI, are taller than their line.
      const line = parseFloat(getComputedStyle(el).lineHeight);
      const down = 2 + Math.max(0, (range.getClientRects()[0].height - line) / 2);
      for (let box: HTMLElement = el; dialog.contains(box); box = box.parentElement!) {
        if (getComputedStyle(box).overflow === "visible") continue;
        const r = box.getBoundingClientRect();
        if (letters.left < r.left - 0.5 || letters.right > r.right + 0.5) return true;
        if (letters.top < r.top - down || letters.bottom > r.bottom + down) return true;
      }
      return false;
    })
    .map((el) => el.textContent ?? "");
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
    // Its letters stop growing at 24px, so everything is read. Before, the largest letters
    // did not fit and the text could be cut.
    await expect(cutIn(dialog)).toEqual([]);
    // The box stays inside the window.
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

export const WithATheme: Story = {
  name: "With a theme",
  decorators: [
    (Story) => (
      <PanelFrame theme={neon.vars}>
        <Story />
      </PanelFrame>
    ),
  ],
  play: async ({ canvas, canvasElement }) => {
    await atRest(canvasElement);
    const dialog = canvas.getByRole("alertdialog", { name: "Quit Plinth?" });
    // The colours, the border and the corner of `neon`: `color.sidebar.background` #0c0e15,
    // `color.button.border` #39e3ff, `size.button.border-width` 2px and `size.button.radius` 8px.
    await expect(coloursOf(dialog).background).toBe("rgb(12, 14, 21)");
    const { borderTopWidth, borderTopStyle, borderTopColor } = getComputedStyle(dialog);
    await expect([borderTopWidth, borderTopStyle, borderTopColor]).toEqual(["2px", "solid", "rgb(57, 227, 255)"]);
    await expect(getComputedStyle(dialog).borderTopLeftRadius).toBe("8px");
    // Quit keeps its fixed colours in any theme.
    const quit = within(dialog).getByRole("button", { name: "Quit" });
    await expect(coloursOf(quit)).toEqual({ background: "rgb(178, 58, 72)", text: "rgb(255, 255, 255)" });

    // With the roundest corner a theme allows, the box stops at 24px and its buttons do not.
    const frame = dialog.closest<HTMLElement>(".panel")!;
    const radius = "--plinth-size-button-radius";
    const own = frame.style.getPropertyValue(radius);
    frame.style.setProperty(radius, "48px");
    try {
      await expect(getComputedStyle(dialog).borderTopLeftRadius).toBe("24px");
      await expect(getComputedStyle(quit).borderTopLeftRadius).toBe("48px");
    } finally {
      frame.style.setProperty(radius, own);
    }
  },
};

export const LowWindow: Story = {
  name: "Low window",
  // A window lower than the box with the max theme: 216px, so something has to give. The box
  // keeps its padding of 24px above and below, whatever the window, and the text is what gives way.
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

export const RedWhateverTheSidebarSays: Story = {
  tags: ["!dev", "!autodocs"],
  // A theme that changes every colour of a button, and a halo and a shadow. Quit in the sidebar takes them all; the
  // one of the question, none of them.
  decorators: [
    (Story) => (
      <PanelFrame
        theme={{
          ...neon.vars,
          "--plinth-color-button-background-rest": "#102030",
          "--plinth-color-button-background-pressed": "#203040",
          "--plinth-color-button-text-rest": "#ffe0a0",
          "--plinth-color-button-halo-rest": "#39e3ff80",
          "--plinth-color-button-shadow": "#00000073",
        }}
      >
        <Story />
      </PanelFrame>
    ),
  ],
  play: async ({ canvas, canvasElement }) => {
    await atRest(canvasElement);
    const quit = canvas.getByRole("button", { name: "Quit" });
    await expect(coloursOf(quit)).toEqual({ background: "rgb(178, 58, 72)", text: "rgb(255, 255, 255)" });
    await expect(getComputedStyle(quit).boxShadow).not.toMatch(/rgba?\((?!0, 0, 0, 0\))/);
    // What it changes to when it is touched is Quit's too.
    await expect(getComputedStyle(quit).getPropertyValue("--plinth-color-button-background-pressed").trim()).toBe("#c64a58");
    const cancel = canvas.getByRole("button", { name: "Cancel" });
    await expect(coloursOf(cancel).background).toBe("rgb(16, 32, 48)");
  },
};
