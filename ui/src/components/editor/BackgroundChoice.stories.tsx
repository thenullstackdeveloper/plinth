import type { Meta, StoryObj } from "@storybook/react-vite";
import { expect, fn, mocked } from "storybook/test";

import { BackgroundChoice } from "./BackgroundChoice";

const MIST = {
  uri: `data:image/svg+xml;base64,${btoa('<svg xmlns="http://www.w3.org/2000/svg" width="8" height="8"><rect width="8" height="8" fill="#305070"/></svg>')}`,
  mask: false,
};
const WHERE = ["Behind the whole panel", "Only behind the pages"];

const meta = {
  title: "Components/BackgroundChoice",
  component: BackgroundChoice,
  parameters: { window: "settings" },
  args: { image: undefined, name: null, onPick: fn(), onRemove: fn() },
  render: (args) => (
    <main className="settings-window">
      <BackgroundChoice {...args} />
    </main>
  ),
} satisfies Meta<typeof BackgroundChoice>;

export default meta;
type Story = StoryObj<typeof meta>;

/** Of the whole template: where it will go is chosen before there is one too. */
export const WithoutOne: Story = {
  args: { where: "panel", onWhere: fn() },
  play: async ({ canvas, canvasElement }) => {
    await expect(await canvas.findByRole("group", { name: "Background" })).toHaveTextContent("No image");
    await expect(canvas.getByRole("button", { name: "Choose an image…" })).toBeEnabled();
    await expect(canvas.queryByRole("button", { name: "Remove" })).toBeNull();
    await expect(canvas.getByRole("button", { name: WHERE[0] })).toHaveAttribute("aria-pressed", "true");
    await expect(canvas.getByRole("button", { name: WHERE[1] })).toHaveAttribute("aria-pressed", "false");
    await expect(canvasElement.querySelector("img")).toBeNull();
  },
};

export const BehindThePages: Story = {
  args: { image: MIST, name: "mist.webp", where: "pages", onWhere: fn() },
  play: async ({ canvas, canvasElement }) => {
    await expect(await canvas.findByRole("group", { name: "Background" })).toHaveTextContent("mist.webp");
    await expect(canvasElement.querySelector("img")).toHaveAttribute("src", MIST.uri);
    await expect(canvas.getByRole("button", { name: "Change…" })).toBeEnabled();
    await expect(canvas.getByRole("button", { name: "Remove" })).toBeEnabled();
    await expect(canvas.getByRole("button", { name: WHERE[1] })).toHaveAttribute("aria-pressed", "true");
  },
};

/** One of two, or one that is not to be moved: it says which it is, and there is nothing to choose. */
export const OneOfTwo: Story = {
  args: { image: MIST, name: "mist.webp", where: "panel" },
  play: async ({ canvas }) => {
    await expect(await canvas.findByRole("group", { name: "Background" })).toHaveTextContent(WHERE[0]);
    await expect(canvas.queryByText(WHERE[1])).toBeNull();
    for (const name of WHERE) await expect(canvas.queryByRole("button", { name })).toBeNull();
  },
};

/** Without any of its own, a page has that of the template. */
export const OfAPage: Story = {
  play: async ({ canvas }) => {
    await expect(await canvas.findByRole("group", { name: "Background" })).toHaveTextContent(/template/i);
    await expect(canvas.getByRole("button", { name: "Choose an image…" })).toBeEnabled();
    for (const name of WHERE) await expect(canvas.queryByText(name)).toBeNull();
  },
};

export const LongName: Story = {
  args: { image: MIST, name: "the-gates-of-the-burning-fortress-at-the-end-of-the-w.webp", where: "panel", onWhere: fn() },
  play: async ({ canvas }) => {
    const row = await canvas.findByRole("group", { name: "Background" });
    await expect(row.scrollWidth).toBeLessThanOrEqual(row.clientWidth);
    await expect(canvas.getByRole("button", { name: "Remove" })).toBeVisible();
  },
};

export const ReadOnly: Story = {
  args: { image: MIST, name: "mist.webp", where: "panel", onWhere: fn(), disabled: true },
  play: async ({ canvas }) => {
    await expect((await canvas.findAllByRole("button")).length).toBeGreaterThanOrEqual(4);
    for (const one of canvas.getAllByRole("button")) await expect(one).toBeDisabled();
    await expect(canvas.getByRole("group", { name: "Background" })).toHaveTextContent("mist.webp");
  },
};

export const EachThingCallsItsOwn: Story = {
  tags: ["!dev", "!autodocs"],
  args: { image: MIST, name: "mist.webp", where: "panel", onWhere: fn() },
  play: async ({ args, canvas, userEvent }) => {
    await userEvent.click(await canvas.findByRole("button", { name: "Change…" }));
    await userEvent.click(canvas.getByRole("button", { name: WHERE[1] }));
    // Where it is already is no change.
    await userEvent.click(canvas.getByRole("button", { name: WHERE[0] }));
    await userEvent.click(canvas.getByRole("button", { name: "Remove" }));
    await expect(mocked(args.onPick)).toHaveBeenCalledOnce();
    await expect(mocked(args.onWhere!).mock.calls).toEqual([["pages"]]);
    await expect(mocked(args.onRemove)).toHaveBeenCalledOnce();
  },
};
