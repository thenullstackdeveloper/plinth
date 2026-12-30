import type { Meta, StoryObj } from "@storybook/react-vite";
import { expect, fn, mocked } from "storybook/test";

import { DEFAULT_EDITOR } from "../../../e2e/fakeBackend";
import { ButtonList } from "./ButtonList";

const { template, images, launchers } = DEFAULT_EDITOR;

const meta = {
  title: "Components/ButtonList",
  component: ButtonList,
  parameters: { window: "settings" },
  args: { template, images, launchers, page: "/menus", chosen: "map", onChoose: fn() },
  // Alone in its window, whose colours and letters it takes.
  render: (args) => (
    <main className="settings-window">
      <ButtonList {...args} />
    </main>
  ),
} satisfies Meta<typeof ButtonList>;

export default meta;
type Story = StoryObj<typeof meta>;

export const OfAPage: Story = {
  play: async ({ canvas }) => {
    const names = canvas.getAllByRole("button").map((button) => button.textContent);
    await expect(names).toEqual([
      "Map M",
      "Build B",
      "Heal Shift + 7Long press: Shift + 8",
      "Raid Go to: folder Raid",
      "Lock Lock the panel",
    ]);
  },
};

export const Found: Story = {
  play: async ({ canvas, userEvent }) => {
    await userEvent.type(canvas.getByRole("searchbox"), "shift + 8");
    await expect(canvas.getAllByRole("button").map((button) => button.textContent)).toHaveLength(1);
    await expect(canvas.getByRole("button")).toHaveTextContent("Heal");
  },
};

export const NoneFound: Story = {
  play: async ({ canvas, userEvent }) => {
    await userEvent.type(canvas.getByRole("searchbox"), "nothing");
    await expect(canvas.getByText("No button matches.")).toBeVisible();
  },
};

export const ChoosingOneCallsOnChoose: Story = {
  tags: ["!dev", "!autodocs"],
  play: async ({ args, canvas, userEvent }) => {
    await userEvent.click(canvas.getByRole("button", { name: /^Build/ }));
    await expect(mocked(args.onChoose).mock.calls).toEqual([["build"]]);
  },
};
