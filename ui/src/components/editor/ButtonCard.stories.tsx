import type { Meta, StoryObj } from "@storybook/react-vite";
import { expect, fn, mocked, within } from "storybook/test";

import { DEFAULT_EDITOR } from "../../../e2e/fakeBackend";
import type { EditAction, EditButton } from "../../adapters/panelApi";
import { NO_LOOK } from "../../look";
import { ButtonCard } from "./ButtonCard";
import { saying } from "../../testing/saying";

const { template, images, launchers } = DEFAULT_EDITOR;
const [MAP] = template.buttons;
const doing = (tap: EditAction | null): EditButton => ({ ...MAP, tap });

const meta = {
  title: "Components/ButtonCard",
  component: ButtonCard,
  parameters: { window: "settings" },
  args: { template, button: MAP, image: images["lucide:map"], launchers, readOnly: false, onChange: fn(), onRemove: fn(), onCopy: fn() },
  // Alone in its window, whose colours and letters it takes.
  render: (args) => (
    <main className="settings-window">
      <ButtonCard {...args} />
    </main>
  ),
} satisfies Meta<typeof ButtonCard>;

export default meta;
type Story = StoryObj<typeof meta>;

export const AKey: Story = {
  play: async ({ canvas }) => {
    await expect(canvas.getByRole("region", { name: "Map" })).toBeVisible();
    await expect(canvas.getByRole("button", { name: /^Press (a new|the) key/ })).toHaveTextContent("M");
  },
};

export const AHeldKey: Story = {
  args: { button: doing({ kind: "hold", key: "w" }) },
  play: async ({ canvas }) => {
    await expect(canvas.getByRole("tab", { name: "Tap W · until another tap" })).toBeVisible();
  },
};

export const AMacro: Story = {
  args: {
    button: doing({
      kind: "steps",
      steps: [
        { kind: "keys", keys: ["shift+m"], holdMs: 800 },
        { kind: "wait", ms: 200 },
        { kind: "keys", keys: ["c"], holdMs: null },
      ],
    }),
  },
  play: async ({ canvas }) => {
    await expect(canvas.getByText("3 steps: Shift + M for 800 ms → wait 200 ms → C")).toBeVisible();
    await expect(canvas.getAllByRole("listitem")).toHaveLength(3);
    await expect(canvas.getByRole("button", { name: "Macro" })).toHaveAttribute("aria-pressed", "true");
  },
};

export const HowItLooks: Story = {
  play: async ({ canvas, userEvent }) => {
    await userEvent.click(canvas.getByRole("tab", { name: /^Look/ }));
    await expect(canvas.getByRole("tabpanel")).toHaveTextContent("lucide:map");
    await expect(canvas.queryByRole("group", { name: "What it does" })).toBeNull();
  },
};

export const ReadOnly: Story = { args: { readOnly: true } };

export const AnApplication: Story = {
  args: { button: { ...doing({ kind: "app", action: "app.launch:razer" }), look: NO_LOOK } },
  play: async ({ canvas }) => {
    await expect(canvas.getByText(saying("The panel does not show it: razer is not on this computer, or is hidden."))).toBeVisible();
    await expect(canvas.getByRole("combobox", { name: "Application" })).toHaveValue("razer");
  },
};

export const SomewhereElse: Story = {
  args: { button: doing({ kind: "app", action: "app.open_folder:raid" }) },
  play: async ({ canvas }) => {
    await expect(canvas.getByRole("combobox", { name: "Where to" })).toHaveDisplayValue("Folder Raid");
  },
};

export const OfPlinth: Story = {
  args: { button: doing({ kind: "app", action: "app.toggle_lock" }) },
  play: async ({ canvas, userEvent }) => {
    await userEvent.click(canvas.getByRole("tab", { name: /^Long press/ }));
    await expect(canvas.getByText("This button only takes a tap.")).toBeVisible();
    await userEvent.click(canvas.getByRole("tab", { name: /^Tap/ }));
    // It has an icon of its own, and quitting took none.
    await expect(canvas.getByRole("option", { name: "Quit Plinth" })).toBeEnabled();
  },
};

export const ThreeGestures: Story = {
  args: { button: { ...MAP, longPress: { kind: "hold", key: "w" }, doubleTap: { kind: "keys", keys: ["n"] } } },
  play: async ({ canvas, userEvent }) => {
    await userEvent.click(canvas.getByRole("tab", { name: /^Double tap/ }));
    await expect(canvas.getByText(/waits 300 ms/)).toBeVisible();
    await expect(canvas.getByText(/Another gesture of this button already holds/)).toBeVisible();
  },
};

export const TwoStates: Story = {
  args: {
    button: {
      ...MAP,
      shows: true,
      faces: [{ value: "on", label: "Unmute", labelLanguage: null, tap: { kind: "keys", keys: ["f14"] }, look: NO_LOOK }],
    },
  },
  // What each state sent was in a list, only to be read. Now a state is chosen, and the card is of that one.
  play: async ({ canvas }) => {
    await expect(canvas.queryByRole("listitem")).toBeNull();
    const states = within(canvas.getByRole("group", { name: "State" })).getAllByRole("button");
    await expect(states.map((one) => one.getAttribute("aria-pressed"))).toEqual(["true", "false"]);
    await expect(canvas.getByRole("button", { name: /^Press (a new|the) key/ })).toHaveTextContent("M");
  },
};

const RUN: EditAction = {
  kind: "loop",
  steps: [{ kind: "keys", keys: ["f"], holdMs: null }],
  asKeys: true,
  everyMs: 1500,
};

export const AnotherKeyKeepsHowItIsPressed: Story = {
  tags: ["!dev", "!autodocs"],
  args: { button: doing(RUN) },
  play: async ({ args, canvas, userEvent }) => {
    await userEvent.click(canvas.getByRole("button", { name: /^Press (a new|the) key/ }));
    await userEvent.keyboard("[KeyG]");
    await expect(mocked(args.onChange).mock.calls).toEqual([
      [doing({ ...RUN, steps: [{ kind: "keys", keys: ["g"], holdMs: null }] }), undefined],
    ]);
  },
};
