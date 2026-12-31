import type { Meta, StoryObj } from "@storybook/react-vite";
import { invoke } from "@tauri-apps/api/core";
import { expect, fn, mocked } from "storybook/test";

import { PictureField } from "./PictureField";

const FIRE = {
  uri: `data:image/svg+xml;base64,${btoa('<svg xmlns="http://www.w3.org/2000/svg" width="8" height="8"><rect width="8" height="8" fill="#c03010"/></svg>')}`,
  mask: false,
};
const PICKED = { id: 7, name: "fire.svg", uri: FIRE.uri, width: 1024, height: 683, was: null };

/** What Rust answers when a picture is asked for. */
const picks = (answer: () => Promise<unknown>) => () => {
  mocked(invoke).mockImplementation(answer);
};

const meta = {
  title: "Components/PictureField",
  component: PictureField,
  parameters: { window: "settings" },
  args: { image: null, images: { "images/fire.svg": FIRE }, readOnly: false, onImage: fn(), onPicture: fn() },
  beforeEach: picks(async () => PICKED),
  render: (args) => (
    <main className="settings-window">
      <PictureField {...args} />
    </main>
  ),
} satisfies Meta<typeof PictureField>;

export default meta;
type Story = StoryObj<typeof meta>;

export const WithoutAnImage: Story = {
  play: async ({ canvas }) => {
    await expect(canvas.getByRole("group", { name: "Image" })).toBeVisible();
    await expect(canvas.getByRole("button", { name: "Choose…" })).toBeEnabled();
    await expect(canvas.getByRole("button", { name: "Remove the image" })).toBeDisabled();
  },
};

export const WithAnImage: Story = {
  args: { image: { kind: "file", path: "images/fire.svg" } },
  play: async ({ args, canvas, canvasElement, userEvent }) => {
    const name = canvas.getByText("fire.svg", { exact: true });
    await expect(name).toBeVisible();
    await expect(name.getBoundingClientRect().width).toBeGreaterThan(20);
    await expect(canvasElement.querySelector("img")).toHaveAttribute("src", FIRE.uri);
    await userEvent.click(canvas.getByRole("button", { name: "Remove the image" }));
    await expect(mocked(args.onImage).mock.calls).toEqual([[null]]);
  },
};

export const ReadOnly: Story = {
  args: { image: { kind: "file", path: "images/fire.svg" }, readOnly: true },
  play: async ({ canvas }) => {
    await expect(canvas.getByRole("button", { name: "Choose…" })).toBeDisabled();
    await expect(canvas.getByRole("button", { name: "Remove the image" })).toBeDisabled();
  },
};

export const MadeSmaller: Story = {
  beforeEach: picks(async () => ({ ...PICKED, was: [3000, 2000] })),
  play: async ({ canvas, userEvent }) => {
    await userEvent.click(canvas.getByRole("button", { name: "Choose…" }));
    const told = await canvas.findByRole("status");
    await expect(told).toHaveTextContent("3000 × 2000");
    await expect(told).toHaveTextContent("1024 × 683");
  },
};

/** It is as large as it was: only its weight is said. */
export const MadeLighter: Story = {
  beforeEach: picks(async () => ({ ...PICKED, weighed: [6 * 1024 * 1024, 700 * 1024] })),
  play: async ({ canvas, userEvent }) => {
    await userEvent.click(canvas.getByRole("button", { name: "Choose…" }));
    await expect(await canvas.findByRole("status")).toHaveTextContent("It weighed 6 MB and weighs 0.7 MB now, to fit in the template.");
  },
};

export const NotPut: Story = {
  beforeEach: picks(async () => {
    throw { message: "`film.gif` is animated and has 3 MB. The most is 1 MB.", original: null };
  }),
  play: async ({ args, canvas, userEvent }) => {
    await userEvent.click(canvas.getByRole("button", { name: "Choose…" }));
    await expect(await canvas.findByRole("alert")).toHaveTextContent("The most is 1 MB.");
    await expect(mocked(args.onImage)).not.toHaveBeenCalled();
    await expect(mocked(args.onPicture)).not.toHaveBeenCalled();
  },
};

/** The drawing goes first: the button would be without it for a moment. */
export const ChoosingOneGivesItsDrawing: Story = {
  tags: ["!dev", "!autodocs"],
  play: async ({ args, canvas, userEvent }) => {
    await userEvent.click(canvas.getByRole("button", { name: "Choose…" }));
    await expect(mocked(invoke).mock.calls).toEqual([["pick_picture", { use: "image" }]]);
    await expect(mocked(args.onPicture).mock.calls).toEqual([["new:7", FIRE]]);
    await expect(mocked(args.onImage).mock.calls).toEqual([[{ kind: "new", id: 7 }]]);
    const [[drawing], [image]] = [mocked(args.onPicture), mocked(args.onImage)].map((one) => one.mock.invocationCallOrder);
    await expect(drawing).toBeLessThan(image);
  },
};
