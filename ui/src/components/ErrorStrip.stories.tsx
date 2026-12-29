import type { Meta, StoryObj } from "@storybook/react-vite";
import { expect, fn } from "storybook/test";

import { ErrorStrip } from "./ErrorStrip";

const meta = {
  title: "Components/ErrorStrip",
  component: ErrorStrip,
  // A docs page with the description of the component and of each prop.
  tags: ["autodocs"],
  args: {
    error: {
      failed: { what: "press", button: "Música" },
      reason: "chrome could not be opened: The system cannot find the file specified. (0x80070002)",
    },
    onDismiss: fn(),
  },
} satisfies Meta<typeof ErrorStrip>;

export default meta;
type Story = StoryObj<typeof meta>;

/** The middle of `el`, as a pointer event says it. */
function middleOf(el: HTMLElement) {
  const at = el.getBoundingClientRect();
  return { clientX: at.left + at.width / 2, clientY: at.top + at.height / 2 };
}

/** A pointer of `pointerType` that goes down on the middle of `el` and lifts at `up`. */
function tap(el: HTMLElement, pointerType: "touch" | "mouse", up = middleOf(el), button = 0) {
  const pointer = { pointerId: 7, pointerType, isPrimary: true, button, bubbles: true };
  el.dispatchEvent(new PointerEvent("pointerdown", { ...pointer, ...middleOf(el), buttons: 1 }));
  el.dispatchEvent(new PointerEvent("pointerup", { ...pointer, ...up, buttons: 0 }));
}

export const Default: Story = {
  name: "Default",
  play: async ({ args, canvas }) => {
    const alert = canvas.getByRole("alert");
    await expect([...alert.children].map((line) => line.textContent)).toEqual([
      '"Música" did not work',
      args.error.reason,
    ]);
    // It does not take the focus: the panel never does.
    await expect(alert.contains(document.activeElement)).toBe(false);
  },
};

export const InSpanish: Story = {
  name: "In Spanish",
  parameters: { language: "es" },
  play: async ({ args, canvas }) => {
    // Only the first line is Plinth's: the reason stays as Rust wrote it.
    const lines = [...canvas.getByRole("alert").children].map((line) => line.textContent);
    await expect(lines).toEqual(["«Música» no funcionó", args.error.reason]);
  },
};

export const LongTexts: Story = {
  name: "Long texts",
  args: { error: { failed: { what: "press", button: "A very long label ".repeat(20) }, reason: "A very long reason. ".repeat(40) } },
  play: async ({ canvas }) => {
    for (const line of canvas.getByRole("alert").children) {
      // One line, with more text than it shows.
      await expect(line.getBoundingClientRect().height).toBe(20);
      await expect(line.scrollWidth).toBeGreaterThan(line.clientWidth);
      await expect(getComputedStyle(line).textOverflow).toBe("ellipsis");
    }
  },
};

/** The lift dismisses it, with no click after it, as every panel button presses. */
export const ALiftDismisses: Story = {
  tags: ["!dev", "!autodocs"],
  play: async ({ args, canvas }) => {
    const alert = canvas.getByRole("alert");
    tap(alert, "touch");
    await expect(args.onDismiss).toHaveBeenCalledTimes(1);
    tap(alert, "mouse");
    await expect(args.onDismiss).toHaveBeenCalledTimes(2);
  },
};

/** A finger that lifts off the strip, a right click and a lift that began elsewhere leave it. */
export const OtherLiftsKeepIt: Story = {
  tags: ["!dev", "!autodocs"],
  play: async ({ args, canvas }) => {
    const alert = canvas.getByRole("alert");
    tap(alert, "touch", { clientX: middleOf(alert).clientX, clientY: 10 });
    tap(alert, "mouse", middleOf(alert), 2);
    alert.dispatchEvent(
      new PointerEvent("pointerup", { pointerId: 8, pointerType: "touch", bubbles: true, ...middleOf(alert) }),
    );
    await expect(args.onDismiss).not.toHaveBeenCalled();
  },
};
