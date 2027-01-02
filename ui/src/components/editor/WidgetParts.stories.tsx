import type { Meta, StoryObj } from "@storybook/react-vite";
import { expect, fn, mocked } from "storybook/test";

import { widgetCardsIn } from "../../../e2e/fakeBackend";
import type { PartValue } from "../../adapters/panelApi";
import { WidgetParts } from "./WidgetParts";

const [card] = widgetCardsIn("en");
const [radar, gauge, bar] = card.looks;
const colour = (colour: string): PartValue => ({ kind: "colour", colour });
/** How each colour of a radar is painted while the template writes none. */
const COLOURS = { signal: "#e6e8f0", signal_alarm: "#e23645", mark: "#e6505d", key_alarm: "#491d20", text_alarm: "#f7e3e5", border_alarm: "#e23645" };
const WRITTEN = { signal: colour("#7dffa0"), signal_alarm: colour("#ff7a5c"), turn: { kind: "time", ms: 2500 } } satisfies Record<string, PartValue>;
const GLASS = "widgets/performance-meter/glass.svg";
const DRAWN = { uri: "data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 8 8'%3E%3Cpath fill='%23004400' d='M0 0h8v8H0z'/%3E%3C/svg%3E", mask: false };

const meta = {
  title: "Components/WidgetParts",
  component: WidgetParts,
  parameters: { window: "settings" },
  args: {
    card,
    look: radar,
    parts: {},
    colours: { colours: COLOURS, failures: [] },
    keys: 2,
    images: {},
    readOnly: false,
    onPart: fn(),
    onAllBack: fn(),
    onPicture: fn(),
  },
  // Alone in its window, whose colours and letters it takes.
  render: (args) => (
    <main className="settings-window">
      <WidgetParts {...args} />
    </main>
  ),
} satisfies Meta<typeof WidgetParts>;

export default meta;
type Story = StoryObj<typeof meta>;

/** Nothing of it is the template's: each colour is as it is painted, and there is nothing to take back. */
export const AsItComes: Story = {
  play: async ({ canvas, canvasElement }) => {
    await expect(canvas.getByRole("group", { name: "Radar in this template" })).toBeVisible();
    await expect(canvas.getByText("Changes 2 keys of this template")).toBeVisible();
    await expect(canvasElement.querySelectorAll("[data-part]")).toHaveLength(9);
    await expect(canvas.getByRole("combobox", { name: "One turn" })).toHaveValue("4000");
    await expect(canvasElement.querySelectorAll(".widget-parts__back, .widget-parts__all-back")).toHaveLength(0);
  },
};

/** Each part of the template has its way back, and there is one for all of them. */
export const Changed: Story = {
  args: { parts: { ...WRITTEN, glass: { kind: "image", image: { kind: "file", path: GLASS } } }, colours: { colours: { ...COLOURS, signal: "#7dffa0", signal_alarm: "#ff7a5c" }, failures: [] }, images: { [GLASS]: DRAWN } },
  play: async ({ canvas, canvasElement }) => {
    await expect(canvas.getByRole("combobox", { name: "One turn" })).toHaveValue("2500");
    await expect(canvas.getByText("glass.svg")).toBeVisible();
    const back = [...canvasElement.querySelectorAll(".widget-parts__back")].map((one) => one.closest("[data-part]")?.getAttribute("data-part"));
    await expect(back.sort()).toEqual(["glass", "signal", "signal_alarm", "turn"]);
    await expect(canvasElement.querySelectorAll(".widget-parts__all-back")).toHaveLength(1);
  },
};

export const OfAGauge: Story = {
  args: { look: gauge, colours: { colours: { fill: "#33ccff" }, failures: [] }, parts: { fill: colour("#33ccff") }, keys: 1 },
  play: async ({ canvas, canvasElement }) => {
    await expect(canvas.getByText("Changes 1 key of this template")).toBeVisible();
    await expect(canvasElement.querySelectorAll("[data-part]")).toHaveLength(12);
    await expect(canvas.queryByRole("combobox")).toBeNull();
  },
};

/** A picture for each of its levels, in their order, each with its own file and its way back. */
export const EachPicture: Story = {
  args: {
    look: bar,
    parts: Object.fromEntries(["glass", "glass_warn", "glass_alarm"].map((part) => [part, { kind: "image", image: { kind: "file", path: `widgets/performance-meter/${part}.svg` } }])),
    images: Object.fromEntries(["glass", "glass_warn", "glass_alarm"].map((part) => [`widgets/performance-meter/${part}.svg`, DRAWN])),
  },
  play: async ({ canvas, canvasElement }) => {
    const pictures = [...canvasElement.querySelectorAll<HTMLElement>('[data-kind="image"] [data-part]')];
    await expect(pictures.map((one) => one.dataset.part)).toEqual(["glass", "glass_warn", "glass_alarm"]);
    for (const one of pictures) {
      await expect(one).toHaveTextContent(`${one.dataset.part}.svg`);
      await expect(one.querySelectorAll(".widget-parts__back")).toHaveLength(1);
    }
    await expect(canvas.getByRole("group", { name: "Glass in the warning" })).toBe(pictures[1]);
  },
};

/** What is written is used as it is, and it is said that nobody will see it. */
export const NotSeen: Story = {
  args: {
    parts: { signal: colour("#202020"), text_alarm: colour("#501010") },
    colours: {
      colours: { ...COLOURS, signal: "#202020", text_alarm: "#501010" },
      failures: [
        { part: "signal", ratio: 1.13, required: 3 },
        { part: "text_alarm", ratio: 1.39, required: 4.5 },
      ],
    },
  },
  play: async ({ canvas }) => {
    const said = canvas.getByRole("status");
    await expect(said).toHaveTextContent(/^Too little contrast to see well: .*signal.* 1\.1 .*3.*text in the alarm.* 1\.3 .*4\.5/i);
  },
};

/** Its file cannot be changed here without losing something: it says why, and what it says is seen. */
export const ByHand: Story = {
  args: { parts: WRITTEN, card: { ...card, byHand: { message: "`widget.yaml` can only be changed by hand.", original: null } } },
  play: async ({ canvas, canvasElement }) => {
    await expect(canvas.getByText(/can only be changed by hand/)).toBeVisible();
    await expect(canvasElement.querySelectorAll("button:enabled, select:enabled")).toHaveLength(0);
  },
};

export const ReadOnly: Story = {
  args: { parts: WRITTEN, readOnly: true },
  play: async ({ canvas, canvasElement }) => {
    await expect(canvas.getByRole("combobox", { name: "One turn" })).toBeDisabled();
    await expect(canvasElement.querySelectorAll("button:enabled, select:enabled")).toHaveLength(0);
  },
};

/** Until Rust says how they are painted, only those of the template are known. */
export const NotKnownYet: Story = {
  args: { parts: { signal: colour("#7dffa0") }, colours: undefined },
  play: async ({ canvasElement }) => {
    const button = (part: string) => canvasElement.querySelector(`[data-part="${part}"] .widget-parts__colour`);
    await expect(button("signal")).toBeEnabled();
    await expect(button("mark")).toBeDisabled();
  },
};

/** Each part by its name, with the change it goes on with while it is gone over. */
export const EachChangeIsToldOnce: Story = {
  tags: ["!dev", "!autodocs"],
  args: { parts: WRITTEN },
  play: async ({ args, canvas, canvasElement, userEvent }) => {
    const part = (name: string) => canvasElement.querySelector(`[data-part="${name}"]`) as HTMLElement;
    await userEvent.selectOptions(canvas.getByRole("combobox", { name: "One turn" }), "20000");
    await expect(mocked(args.onPart).mock.lastCall?.slice(0, 2)).toEqual(["turn", { kind: "time", ms: 20_000 }]);
    await userEvent.click(part("turn").querySelector(".widget-parts__back") as HTMLElement);
    await expect(mocked(args.onPart).mock.lastCall?.slice(0, 2)).toEqual(["turn", null]);

    await userEvent.click(part("mark").querySelector(".widget-parts__colour") as HTMLElement);
    const code = canvas.getByRole("textbox", { name: "Code" });
    await userEvent.clear(code);
    await userEvent.type(code, "#ffcc00");
    await expect(mocked(args.onPart).mock.lastCall?.slice(0, 2)).toEqual(["mark", colour("#ffcc00")]);
    const [, , join] = mocked(args.onPart).mock.lastCall ?? [];
    await expect(join, "what is gone over is undone at once, and apart from other parts").toContain("mark");
    await userEvent.click(canvas.getByRole("button", { name: "Close" }));

    await expect(mocked(args.onAllBack)).not.toHaveBeenCalled();
    await userEvent.click(canvasElement.querySelector(".widget-parts__all-back") as HTMLElement);
    await expect(mocked(args.onAllBack)).toHaveBeenCalledOnce();
  },
};
