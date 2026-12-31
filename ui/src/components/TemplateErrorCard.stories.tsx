import type { Meta, StoryObj } from "@storybook/react-vite";
import { expect, fn, within } from "storybook/test";

import { TemplateErrorCard } from "./TemplateErrorCard";
import { saying } from "../testing/saying";

const message = "components `a` and `b` share a cell on page 0";

const meta = {
  title: "Components/TemplateErrorCard",
  component: TemplateErrorCard,
  // A docs page with the description of the component and of each prop.
  tags: ["autodocs"],
  args: { error: { name: "broken", message, original: null }, onClose: fn() },
} satisfies Meta<typeof TemplateErrorCard>;

export default meta;
type Story = StoryObj<typeof meta>;

export const Default: Story = {
  name: "Default",
  play: async ({ canvas }) => {
    const alert = canvas.getByRole("alert");
    await expect(alert).toHaveTextContent("broken did not load");
    await expect(alert).toHaveTextContent("components a and b share a cell on page 0");
    await expect([...alert.querySelectorAll("code")].map((name) => name.textContent)).toEqual(["broken", "a", "b"]);
    await expect(within(alert).getByRole("button", { name: "Close" })).toBeVisible();
    // It does not take the focus: the panel never does.
    await expect(alert.contains(document.activeElement)).toBe(false);
    // The card reads on the panel's tokens: `color.sidebar.background` #191b26
    // and `color.button.text.rest` #e6e8f0 in themes/default.json.
    const style = getComputedStyle(alert);
    await expect(style.backgroundColor).toBe("rgb(25, 27, 38)");
    await expect(style.color).toBe("rgb(230, 232, 240)");
  },
};

export const InSpanish: Story = {
  name: "In Spanish",
  parameters: { language: "es" },
  args: {
    error: {
      name: "broken",
      message: "falta `id` en `/pages/0`",
      original: 'the template does not satisfy the schema at `/pages/0`: "id" is a required property',
    },
  },
  play: async ({ canvas }) => {
    const alert = canvas.getByRole("alert");
    await expect(alert).toHaveTextContent("broken no se cargó");
    // The reason is in Spanish, and under it, smaller, the original in English.
    await expect(within(alert).getByText(saying("falta id en /pages/0"))).toBeVisible();
    const original = alert.querySelector('[lang="en"]')!;
    await expect(original).toHaveTextContent('the template does not satisfy the schema at /pages/0: "id" is a required property');
    await expect(original).toBeVisible();
    await expect(within(alert).getAllByRole("button").map((b) => b.textContent)).toEqual(["Cerrar"]);
  },
};

/** One that was deleted with the settings closed by the time it ended: nobody else says it. */
export const NotAllDeleted: Story = {
  args: {
    error: { name: "raid", message: "applications.json could not be written: the disk is full.", original: null, deleting: ["Notepad", "V Rising"] },
  },
  play: async ({ canvas }) => {
    const alert = canvas.getByRole("alert");
    await expect(alert).toHaveTextContent("Delete raid");
    await expect(alert).not.toHaveTextContent("did not load");
    await expect(alert).toHaveTextContent("these applications still have it: Notepad, V Rising. applications.json could not be written: the disk is full.");
  },
};

/** One that could not be: why says already which one it is. */
export const NotDeleted: Story = {
  tags: ["!dev", "!autodocs"],
  args: { error: { name: "raid", message: "`raid` could not be deleted: it is still there", original: null, deleting: [] } },
  play: async ({ canvas }) => {
    const alert = canvas.getByRole("alert");
    await expect(alert).toHaveTextContent("Delete raid");
    await expect(alert).toHaveTextContent("raid could not be deleted: it is still there");
    await expect(alert).not.toHaveTextContent("The template is deleted");
  },
};

export const CloseCallsOnClose: Story = {
  tags: ["!dev", "!autodocs"],
  play: async ({ args, canvas, userEvent }) => {
    await expect(args.onClose).not.toHaveBeenCalled();
    await userEvent.click(canvas.getByRole("button", { name: "Close" }));
    await expect(args.onClose).toHaveBeenCalledTimes(1);
  },
};

/**
 * A finger's lift closes it, with no click after it: on a Windows touch
 * screen the first tap after a swipe brings no click, as every panel button
 * knows (they all press as the pointer lifts).
 */
export const AFingerLiftCloses: Story = {
  tags: ["!dev", "!autodocs"],
  play: async ({ args, canvas }) => {
    const close = canvas.getByRole("button", { name: "Close" });
    const at = close.getBoundingClientRect();
    const point = { clientX: at.left + at.width / 2, clientY: at.top + at.height / 2 };
    const pointer = { pointerId: 7, pointerType: "touch", isPrimary: true, button: 0, bubbles: true, ...point };
    close.dispatchEvent(new PointerEvent("pointerdown", { ...pointer, buttons: 1 }));
    close.dispatchEvent(new PointerEvent("pointerup", { ...pointer, buttons: 0 }));
    await expect(args.onClose).toHaveBeenCalledTimes(1);
  },
};
