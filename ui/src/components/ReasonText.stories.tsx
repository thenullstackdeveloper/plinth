import type { Meta, StoryObj } from "@storybook/react-vite";
import { expect } from "storybook/test";

import { ReasonText } from "./ReasonText";

const meta = { title: "Components/ReasonText", component: ReasonText } satisfies Meta<typeof ReasonText>;

export default meta;
type Story = StoryObj<typeof meta>;

export const Once: Story = {
  args: { reason: { message: "`raid` did not load: missing `id`", original: null } },
  play: async ({ canvasElement }) => {
    await expect(canvasElement).toHaveTextContent("`raid` did not load: missing `id`");
    await expect(canvasElement.querySelector("[lang=en]")).toBeNull();
  },
};

export const WithItsOriginal: Story = {
  args: { reason: { message: "`raid` no se cargó: falta `id`", original: "missing `id`" } },
  play: async ({ canvasElement }) => {
    await expect(canvasElement).toHaveTextContent("`raid` no se cargó: falta `id` (missing `id`)");
    await expect(canvasElement.querySelector("[lang=en]")).toHaveTextContent("missing `id`");
  },
};
