import type { Meta, StoryObj } from "@storybook/react-vite";
import { expect, fn, within } from "storybook/test";

import maxTheme from "../testing/fixtures/max-theme.json";
import { PanelFrame } from "../testing/PanelFrame";
import { QuitDialog } from "./QuitDialog";

const meta = {
  component: QuitDialog,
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

/** The colours Chromium paints `el` with. */
function coloursOf(el: HTMLElement): { background: string; text: string } {
  const style = getComputedStyle(el);
  return { background: style.backgroundColor, text: style.color };
}

export const Default: Story = {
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
    // `color.sidebar.background` #191b26 and `color.button.text` #e6e8f0.
    await expect(coloursOf(dialog)).toEqual({ background: "rgb(25, 27, 38)", text: "rgb(230, 232, 240)" });
    // Quit keeps its fixed `color.quit.*` colours, #b23a48 and #ffffff.
    await expect(coloursOf(buttons[1])).toEqual({ background: "rgb(178, 58, 72)", text: "rgb(255, 255, 255)" });
    // The layer covers the whole frame, over the template error card's layer.
    const layer = dialog.parentElement!;
    const frame = layer.closest<HTMLElement>(".panel")!.getBoundingClientRect();
    await expect(layer.getBoundingClientRect()).toEqual(frame);
    await expect(getComputedStyle(layer).zIndex).toBe("2");
    // Never shorter than a finger: `size.touch.min` 44px.
    for (const button of buttons) await expect(button.getBoundingClientRect().height).toBeGreaterThanOrEqual(44);
  },
};

export const MaxTheme: Story = {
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
    for (const button of within(dialog).getAllByRole("button")) {
      const b = button.getBoundingClientRect();
      await expect(b.left).toBeGreaterThanOrEqual(frame.left);
      await expect(b.top).toBeGreaterThanOrEqual(frame.top);
      await expect(b.right).toBeLessThanOrEqual(frame.right);
      await expect(b.bottom).toBeLessThanOrEqual(frame.bottom);
      await expect(b.height).toBeGreaterThanOrEqual(44);
    }
  },
};
