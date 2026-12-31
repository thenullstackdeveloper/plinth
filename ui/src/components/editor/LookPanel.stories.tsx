import type { Meta, StoryObj } from "@storybook/react-vite";
import { expect, fn, mocked, within } from "storybook/test";

import { DEFAULT_EDITOR } from "../../../e2e/fakeBackend";
import { NO_LOOK } from "../../look";
import { LookPanel } from "./LookPanel";

const { template, images } = DEFAULT_EDITOR;
const [MAP] = template.buttons;

const meta = {
  title: "Components/LookPanel",
  component: LookPanel,
  parameters: { window: "settings" },
  args: { button: MAP, images, readOnly: false, onChange: fn(), onPicture: fn() },
  render: (args) => (
    <main className="settings-window">
      <LookPanel {...args} />
    </main>
  ),
} satisfies Meta<typeof LookPanel>;

export default meta;
type Story = StoryObj<typeof meta>;

export const WithAnIcon: Story = {
  play: async ({ canvas, canvasElement }) => {
    await expect(canvas.getByRole("group", { name: "Icon" })).toHaveTextContent("lucide:map");
    await expect(canvasElement.querySelector(".look-panel__icon .editor-icon")).toBeVisible();
    await expect(canvas.getByRole("button", { name: "Remove the icon" })).toBeEnabled();
  },
};

export const WithoutAnIcon: Story = {
  args: { button: { ...MAP, look: NO_LOOK } },
  play: async ({ canvas }) => {
    await expect(canvas.getByRole("group", { name: "Icon" })).toHaveTextContent("No icon");
    await expect(canvas.getByRole("button", { name: "Remove the icon" })).toBeDisabled();
  },
};

export const ReadOnly: Story = {
  args: { readOnly: true },
  play: async ({ canvas }) => {
    // There was one, and now the image has its own.
    const choose = canvas.getAllByRole("button", { name: "Choose…" });
    await expect(choose).toHaveLength(2);
    for (const button of choose) await expect(button).toBeDisabled();
    await expect(canvas.getByRole("button", { name: "Remove the icon" })).toBeDisabled();
  },
};

/** The rest of the look stays: it is only read here. */
export const TakingTheIconAwayKeepsTheRest: Story = {
  tags: ["!dev", "!autodocs"],
  args: { button: { ...MAP, look: { ...MAP.look, tone: "info", sublabel: "Of the world" } } },
  play: async ({ args, canvas, userEvent }) => {
    await userEvent.click(canvas.getByRole("button", { name: "Remove the icon" }));
    const [[button]] = mocked(args.onChange).mock.calls;
    await expect(button).toEqual({ ...args.button, look: { ...args.button.look, icon: null } });
  },
};

const lit = (look: Partial<typeof NO_LOOK>) => ({
  ...MAP,
  shows: true,
  look: { ...MAP.look, tone: "info" },
  faces: [{ value: "on", label: null, labelLanguage: null, tap: null, look: { ...NO_LOOK, ...look } }],
});

/** What it does not have is the button's, and is seen as such. */
export const InAState: Story = {
  args: { button: lit({}), face: 0 },
  play: async ({ canvas }) => {
    const icon = canvas.getByRole("group", { name: "Icon" });
    await expect(icon).toHaveTextContent("lucide:map");
    await expect(icon).toHaveTextContent("Like the button");
    await expect(within(icon).getByRole("button", { name: "Back to the button’s" })).toBeDisabled();
    await expect(canvas.getByRole("group", { name: "Image" })).not.toHaveTextContent("Like the button");
    await expect(canvas.getByRole("button", { name: "Like the button" })).toHaveAttribute("aria-pressed", "true");
    await expect(canvas.queryByRole("group", { name: "Size" })).toBeNull();
  },
};

/** Back to the button’s, what the state has besides stays, and so does the button. */
export const AStateGoesBackOneByOne: Story = {
  tags: ["!dev", "!autodocs"],
  args: { button: lit({ icon: { kind: "named", name: "lucide:lock" }, tone: "danger" }), face: 0 },
  play: async ({ args, canvas, userEvent }) => {
    const icon = canvas.getByRole("group", { name: "Icon" });
    await expect(icon).not.toHaveTextContent("Like the button");
    await userEvent.click(within(icon).getByRole("button", { name: "Back to the button’s" }));
    await expect(mocked(args.onChange).mock.calls[0][0]).toEqual(lit({ tone: "danger" }));
    await userEvent.click(canvas.getByRole("button", { name: "Like the button" }));
    await expect(mocked(args.onChange).mock.calls[1][0]).toEqual(lit({ icon: { kind: "named", name: "lucide:lock" } }));
  },
};

/** It has every row of one of a page but its size, and says why. */
export const InTheSidebar: Story = {
  args: { button: { ...MAP, place: { kind: "sidebar" }, tap: { kind: "app", action: "app.quit" } } },
  play: async ({ canvas }) => {
    for (const name of ["Icon", "Image", "Name", "Tone", "Colours"]) await expect(canvas.getByRole("group", { name })).toBeVisible();
    await expect(canvas.queryByRole("group", { name: "Size" })).toBeNull();
    await expect(canvas.getByText("In the sidebar the size cannot be changed: its buttons share the height.")).toBeVisible();
  },
};
