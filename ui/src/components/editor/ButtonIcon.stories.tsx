import type { Meta, StoryObj } from "@storybook/react-vite";
import { expect } from "storybook/test";

import { DEFAULT_EDITOR } from "../../../e2e/fakeBackend";
import { ButtonIcon } from "./ButtonIcon";

const [ICON] = Object.values(DEFAULT_EDITOR.images);

const meta = {
  title: "Components/ButtonIcon",
  component: ButtonIcon,
  parameters: { window: "settings" },
  args: { image: ICON },
  render: (args) => (
    <main className="settings-window">
      <ButtonIcon {...args} />
    </main>
  ),
} satisfies Meta<typeof ButtonIcon>;

export default meta;
type Story = StoryObj<typeof meta>;

export const OfPlinth: Story = {
  play: async ({ canvasElement }) => {
    const icon = canvasElement.querySelector(".editor-icon--mask");
    await expect(icon && getComputedStyle(icon).maskImage).toContain("data:image/svg+xml");
  },
};

export const FromAFile: Story = {
  args: { image: { ...ICON, mask: false } },
  play: async ({ canvasElement }) => {
    await expect(canvasElement.querySelector("img")).toHaveAttribute("src", ICON.uri);
  },
};

export const AnAddressIsNotPainted: Story = {
  tags: ["!dev", "!autodocs"],
  args: { image: { uri: "https://example.com/icon.png", mask: false } },
  play: async ({ canvasElement }) => {
    await expect(canvasElement.querySelector("img, .editor-icon")).toBeNull();
  },
};
