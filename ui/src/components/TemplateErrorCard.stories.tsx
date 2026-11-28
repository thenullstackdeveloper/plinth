import type { Meta, StoryObj } from "@storybook/react-vite";
import { expect, fn, within } from "storybook/test";

import { TemplateErrorCard } from "./TemplateErrorCard";

const message = "components `a` and `b` share a cell on page 0";

const meta = {
  component: TemplateErrorCard,
  args: { error: { name: "broken", message }, onClose: fn() },
} satisfies Meta<typeof TemplateErrorCard>;

export default meta;
type Story = StoryObj<typeof meta>;

export const Default: Story = {
  play: async ({ canvas }) => {
    const alert = canvas.getByRole("alert");
    await expect(alert).toHaveTextContent("`broken` did not load");
    await expect(alert).toHaveTextContent(message);
    await expect(within(alert).getByRole("button", { name: "Close" })).toBeVisible();
    // It does not take the focus: the panel never does.
    await expect(alert.contains(document.activeElement)).toBe(false);
    // The card reads on the panel's tokens: `color.sidebar.background` #191b26
    // and `color.button.text` #e6e8f0 in default-theme.json.
    const style = getComputedStyle(alert);
    await expect(style.backgroundColor).toBe("rgb(25, 27, 38)");
    await expect(style.color).toBe("rgb(230, 232, 240)");
  },
};

export const CloseCallsOnClose: Story = {
  play: async ({ args, canvas, userEvent }) => {
    await expect(args.onClose).not.toHaveBeenCalled();
    await userEvent.click(canvas.getByRole("button", { name: "Close" }));
    await expect(args.onClose).toHaveBeenCalledTimes(1);
  },
};
