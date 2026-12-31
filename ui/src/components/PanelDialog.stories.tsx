import type { Meta, StoryObj } from "@storybook/react-vite";
import { expect, fireEvent, fn, within } from "storybook/test";

import type { ComponentDto } from "../adapters/panelApi";
import maxTheme from "../testing/fixtures/max-theme.json";
import defaultTheme from "../testing/fixtures/themes/default.json";
import { PanelFrame } from "../testing/PanelFrame";
import { PanelButton } from "./PageView";
import { PanelDialog } from "./PanelDialog";

/** A button of the dialog, as whoever asks gives it. */
const choice = (id: string, label: string): ComponentDto => ({
  id,
  label,
  actionKind: "app",
  appAction: null,
  enabled: true,
  row: 0,
  col: 0,
});

const pressed = fn();

const meta = {
  title: "Components/PanelDialog",
  component: PanelDialog,
  // A docs page with the description of the component and of each prop.
  tags: ["autodocs"],
  args: {
    title: "Start again?",
    text: "The counter goes back to zero.",
    onOutside: fn(),
    children: ["No", "Yes"].map((label) => (
      <PanelButton key={label} component={choice(label, label)} label={label} allowImage={false} onPress={() => pressed(label)} />
    )),
  },
  beforeEach: () => {
    pressed.mockClear();
  },
  decorators: [
    // In the app the panel is the window, so the fixed layer covers the
    // panel; here the frame of the window's size holds it.
    (Story) => (
      <div style={{ contain: "layout", width: "100%", height: "100%" }}>
        <Story />
      </div>
    ),
  ],
} satisfies Meta<typeof PanelDialog>;

export default meta;
type Story = StoryObj<typeof meta>;

/** Until the fade has run, so what is measured and what `axe` sees is the dialog at rest. */
async function atRest(canvasElement: HTMLElement): Promise<void> {
  await Promise.all(canvasElement.getAnimations({ subtree: true }).map((a) => a.finished));
}

/** Where `el` is, as plain numbers: a `DOMRect` has no own fields to compare. */
function placeOf(el: Element): { left: number; top: number; width: number; height: number } {
  const r = el.getBoundingClientRect();
  return { left: r.left, top: r.top, width: r.width, height: r.height };
}

/** `inner` is whole inside `outer`. */
async function expectInside(inner: Element, outer: Element): Promise<void> {
  const [i, o] = [inner.getBoundingClientRect(), outer.getBoundingClientRect()];
  await expect(i.left).toBeGreaterThanOrEqual(o.left);
  await expect(i.top).toBeGreaterThanOrEqual(o.top);
  await expect(i.right).toBeLessThanOrEqual(o.right);
  await expect(i.bottom).toBeLessThanOrEqual(o.bottom);
}

/** The part of `dialog` that its attribute `by` names: its question or its text. */
const partOf = (dialog: HTMLElement, by: "aria-labelledby" | "aria-describedby") =>
  document.getElementById(dialog.getAttribute(by)!)!;

/** The sizes of the dialog, in px: how tall its buttons are and how wide at least, and the letters of its text and of its question. */
interface Sizes {
  button: number;
  atLeastWide: number;
  text: number;
  question: number;
}

/** `dialog` has `sizes`, with its question over its text and, under both, two equal buttons from side to side. */
async function expectSizes(dialog: HTMLElement, sizes: Sizes): Promise<void> {
  const [question, text] = [partOf(dialog, "aria-labelledby"), partOf(dialog, "aria-describedby")];
  const buttons = within(dialog).getAllByRole("button");
  await expect(buttons).toHaveLength(2);
  const labels = buttons.map((button) => within(button).getByText(button.textContent!));
  const [first, last] = buttons.map((button) => button.getBoundingClientRect());

  for (const { height, width } of [first, last]) {
    await expect(height).toBeCloseTo(sizes.button, 0);
    await expect(width).toBeGreaterThanOrEqual(sizes.atLeastWide - 0.5);
  }
  const lettersOf = (el: Element) => getComputedStyle(el).fontSize;
  await expect([text, ...labels].map(lettersOf)).toEqual(Array(3).fill(`${sizes.text}px`));
  await expect(lettersOf(question)).toBe(`${sizes.question}px`);

  await expect(question.getBoundingClientRect().bottom).toBeLessThanOrEqual(text.getBoundingClientRect().top);
  await expect(text.getBoundingClientRect().bottom).toBeLessThanOrEqual(first.top);
  await expect(last.top).toBeCloseTo(first.top, 0);
  await expect(last.width).toBeCloseTo(first.width, 0);
  const { paddingLeft, paddingRight } = getComputedStyle(dialog);
  const inner = dialog.clientWidth - parseFloat(paddingLeft) - parseFloat(paddingRight);
  await expect(last.right - first.left).toBeCloseTo(inner, 0);
}

export const Default: Story = {
  name: "Default",
  play: async ({ canvas, canvasElement }) => {
    await atRest(canvasElement);
    const dialog = canvas.getByRole("alertdialog", { name: "Start again?" });
    await expect(dialog).toHaveAttribute("aria-modal", "true");
    await expect(dialog).toHaveAccessibleDescription("The counter goes back to zero.");
    // The buttons it is given, in their order.
    const buttons = within(dialog).getAllByRole("button");
    await expect(buttons.map((b) => b.textContent)).toEqual(["No", "Yes"]);
    // It does not take the focus: the panel never does.
    await expect(dialog.contains(document.activeElement)).toBe(false);
    // The layer covers the whole frame, over the template error card's layer.
    const layer = dialog.parentElement!;
    await expect(placeOf(layer)).toEqual(placeOf(layer.closest<HTMLElement>(".panel")!));
    await expect(getComputedStyle(layer).zIndex).toBe("2");
    for (const button of buttons) await expectInside(button, dialog);
    // The smallest of its three sizes, in the panel's own window, 900×300: `size.button.min` and `font.label.size`.
    await expectSizes(dialog, { button: 64, atLeastWide: 128, text: 16, question: 20 });
  },
};

export const BetweenTheTwo: Story = {
  name: "Between the two",
  // Wider than the docs page has room for.
  tags: ["!autodocs"],
  decorators: [
    (Story) => (
      <PanelFrame size={{ width: 1536, height: 384 }}>
        <Story />
      </PanelFrame>
    ),
  ],
  play: async ({ canvas, canvasElement }) => {
    await atRest(canvasElement);
    const dialog = canvas.getByRole("alertdialog", { name: "Start again?" });
    // From 375px of height, 1.25 times the smallest.
    await expectSizes(dialog, { button: 80, atLeastWide: 160, text: 20, question: 25 });
  },
};

export const OnATouchScreen: Story = {
  name: "Touch screen",
  parameters: { window: "display" },
  play: async ({ canvas, canvasElement }) => {
    await atRest(canvasElement);
    const dialog = canvas.getByRole("alertdialog", { name: "Start again?" });
    const { width, height } = placeOf(dialog.closest<HTMLElement>(".panel")!);
    await expect([width, height]).toEqual([1920, 480]);
    // From 450px of height, 1.5 times the smallest.
    await expectSizes(dialog, { button: 96, atLeastWide: 192, text: 24, question: 30 });
  },
};

export const OnALargeMonitor: Story = {
  tags: ["!dev", "!autodocs"],
  decorators: [
    (Story) => (
      <PanelFrame size={{ width: 2560, height: 1440 }}>
        <Story />
      </PanelFrame>
    ),
  ],
  play: async ({ canvas, canvasElement }) => {
    await atRest(canvasElement);
    // No larger than on the touch screen.
    const dialog = canvas.getByRole("alertdialog", { name: "Start again?" });
    await expectSizes(dialog, { button: 96, atLeastWide: 192, text: 24, question: 30 });
  },
};

export const Upright: Story = {
  name: "Upright",
  // Taller than the docs page has room for.
  tags: ["!autodocs"],
  decorators: [
    (Story) => (
      <PanelFrame size={{ width: 480, height: 1920 }}>
        <Story />
      </PanelFrame>
    ),
  ],
  play: async ({ canvas, canvasElement }) => {
    await atRest(canvasElement);
    const dialog = canvas.getByRole("alertdialog", { name: "Start again?" });
    await expectInside(dialog, dialog.closest(".panel")!);
    for (const button of within(dialog).getAllByRole("button")) await expectInside(button, dialog);
    // As tall as any, but too narrow to grow.
    await expectSizes(dialog, { button: 64, atLeastWide: 128, text: 16, question: 20 });
  },
};

export const UprightWithTheMaxTheme: Story = {
  tags: ["!dev", "!autodocs"],
  decorators: [
    (Story) => (
      <PanelFrame theme={maxTheme} size={{ width: 480, height: 1920 }}>
        <Story />
      </PanelFrame>
    ),
  ],
  play: async ({ canvas, canvasElement }) => {
    await atRest(canvasElement);
    const dialog = canvas.getByRole("alertdialog", { name: "Start again?" });
    await expectInside(dialog, dialog.closest(".panel")!);
    for (const button of within(dialog).getAllByRole("button")) await expectInside(button, dialog);
    // 40% of the 480px of width: with the 240px of the theme's sidebar the two would not fit.
    await expectSizes(dialog, { button: 96, atLeastWide: 192, text: 24, question: 30 });
  },
};

/** Labels that take two lines of a button, at 24px. */
const TWO_LINES = ["Leave the counter as it is until tomorrow", "Put the counter back to zero for everyone"];

export const SmallButtonLargeLetters: Story = {
  tags: ["!dev", "!autodocs"],
  args: {
    children: TWO_LINES.map((label) => (
      <PanelButton key={label} component={choice(label, label)} label={label} allowImage={false} onPress={() => pressed(label)} />
    )),
  },
  // The smallest button a theme allows, with its largest letters. The theme's lines are higher than the dialog's, which keeps its own.
  decorators: [
    (Story) => (
      <PanelFrame
        theme={{
          ...defaultTheme.vars,
          "--plinth-size-button-min": "44px",
          "--plinth-font-label-size": "48px",
          "--plinth-font-label-line-height": "1.6",
        }}
      >
        <Story />
      </PanelFrame>
    ),
  ],
  play: async ({ canvas, canvasElement }) => {
    await atRest(canvasElement);
    const dialog = canvas.getByRole("alertdialog", { name: "Start again?" });
    for (const label of TWO_LINES) {
      const button = within(dialog).getByRole("button", { name: label });
      await expectInside(button, dialog);
      // Two lines of 24px letters, at 1.2, and the border of 1px on each side.
      await expect(button.getBoundingClientRect().height).toBeCloseTo(2 * 24 * 1.2 + 2, 0);
      const text = within(button).getByText(label);
      await expectInside(text, button);
      await expect(text.getBoundingClientRect().height).toBeCloseTo(2 * 24 * 1.2, 0);
      // All its letters are in those two lines.
      const letters = document.createRange();
      letters.selectNodeContents(text);
      const lines = new Set([...letters.getClientRects()].map(({ top }) => Math.round(top)));
      await expect(lines.size).toBe(2);
    }
  },
};

export const MaxTheme: Story = {
  name: "Max theme",
  // The largest type, borders and padding a theme allows.
  decorators: [
    (Story) => (
      <PanelFrame theme={maxTheme}>
        <Story />
      </PanelFrame>
    ),
  ],
  play: async ({ canvas, canvasElement }) => {
    await atRest(canvasElement);
    const dialog = canvas.getByRole("alertdialog", { name: "Start again?" });
    const frame = dialog.closest<HTMLElement>(".panel")!;
    await expect([placeOf(frame).width, placeOf(frame).height]).toEqual([900, 300]);
    await expectInside(dialog, frame);
    for (const button of within(dialog).getAllByRole("button")) {
      await expectInside(button, dialog);
      const b = button.getBoundingClientRect();
      await expect(b.height).toBeGreaterThanOrEqual(96);
      await expect(b.width).toBeGreaterThanOrEqual(96);
    }
  },
};

export const LowWindow: Story = {
  name: "Low window",
  // Lower than the box with the max theme, so the text gives way, never the buttons.
  decorators: [
    (Story) => (
      <PanelFrame theme={maxTheme}>
        <div data-testid="low-window" style={{ contain: "layout", width: "100%", height: 216 }}>
          <Story />
        </div>
      </PanelFrame>
    ),
  ],
  play: async ({ canvas, canvasElement }) => {
    await atRest(canvasElement);
    const dialog = canvas.getByRole("alertdialog", { name: "Start again?" });
    await expectInside(dialog, canvas.getByTestId("low-window"));
    for (const button of within(dialog).getAllByRole("button")) {
      await expectInside(button, dialog);
      await expect(button.getBoundingClientRect().height).toBeGreaterThanOrEqual(96);
    }
  },
};

export const SmallButtonShortLabels: Story = {
  tags: ["!dev", "!autodocs"],
  decorators: SmallButtonLargeLetters.decorators,
  play: async ({ canvas, canvasElement }) => {
    await atRest(canvasElement);
    // The room of two lines is kept with one: the buttons are as tall whatever they say, 59.6px and not 44px.
    const dialog = canvas.getByRole("alertdialog", { name: "Start again?" });
    await expectSizes(dialog, { button: 2 * 24 * 1.2 + 2, atLeastWide: 128, text: 24, question: 30 });
  },
};

export const SmallLetters: Story = {
  tags: ["!dev", "!autodocs"],
  // The smallest letters a theme allows.
  decorators: [
    (Story) => (
      <PanelFrame theme={{ ...defaultTheme.vars, "--plinth-font-label-size": "12px" }}>
        <Story />
      </PanelFrame>
    ),
  ],
  play: async ({ canvas, canvasElement }) => {
    await atRest(canvasElement);
    // Never smaller than 16px, so larger than those of the theme's keys.
    const dialog = canvas.getByRole("alertdialog", { name: "Start again?" });
    await expectSizes(dialog, { button: 64, atLeastWide: 128, text: 16, question: 20 });
  },
};

/** Windows on each side of where a step starts, by their height and by their width, with the step each has. */
const STEP_EDGES = [
  { width: 900, height: 374, scale: 1 },
  { width: 900, height: 375, scale: 1.25 },
  { width: 599, height: 375, scale: 1 },
  { width: 600, height: 375, scale: 1.25 },
  { width: 900, height: 449, scale: 1.25 },
  { width: 900, height: 450, scale: 1.5 },
  { width: 719, height: 450, scale: 1.25 },
  { width: 720, height: 450, scale: 1.5 },
];

export const WhereEachStepStarts: Story = {
  tags: ["!dev", "!autodocs"],
  render: (args) => (
    <>
      {STEP_EDGES.map(({ width, height }) => (
        <div key={`${width}x${height}`} data-testid={`${width}x${height}`}>
          <PanelFrame size={{ width, height }}>
            <PanelDialog {...args} />
          </PanelFrame>
        </div>
      ))}
    </>
  ),
  play: async ({ canvas, canvasElement }) => {
    await atRest(canvasElement);
    const buttonHeights = STEP_EDGES.map(({ width, height }) => {
      const dialog = within(canvas.getByTestId(`${width}x${height}`)).getByRole("alertdialog");
      return [width, height, within(dialog).getAllByRole("button")[0].getBoundingClientRect().height];
    });
    await expect(buttonHeights).toEqual(STEP_EDGES.map(({ width, height, scale }) => [width, height, 64 * scale]));
  },
};

export const OnlyATouchOutsideAnswers: Story = {
  tags: ["!dev", "!autodocs"],
  play: async ({ args, canvas, canvasElement }) => {
    await atRest(canvasElement);
    const dialog = canvas.getByRole("alertdialog", { name: "Start again?" });
    const layer = dialog.parentElement!;
    const [box, all] = [dialog.getBoundingClientRect(), layer.getBoundingClientRect()];
    const outside = { clientX: all.left + 5, clientY: all.top + 5 };
    const inside = { clientX: box.left + box.width / 2, clientY: box.top + 5 };

    for (const pointerType of ["mouse", "touch"]) {
      const pointer = { pointerId: 1, button: 0, pointerType };
      // A lift alone is of a touch that was there before it.
      await fireEvent.pointerUp(layer, { ...pointer, ...outside });
      // Down on the box, and off it.
      await fireEvent.pointerDown(dialog, { ...pointer, ...inside });
      await fireEvent.pointerUp(layer, { ...pointer, ...outside });
      // Taken by the browser.
      await fireEvent.pointerDown(layer, { ...pointer, ...outside });
      await fireEvent.pointerCancel(layer, { ...pointer, ...outside });
      await fireEvent.pointerUp(layer, { ...pointer, ...outside });
      // Only a click, as a browser sends after a touch.
      await fireEvent.click(layer, outside);
      await expect(args.onOutside, pointerType).not.toHaveBeenCalled();
    }
    // A finger's lift reaches what it went down on, wherever it is: here, over the box.
    const finger = { pointerId: 2, button: 0, pointerType: "touch" };
    await fireEvent.pointerDown(layer, { ...finger, ...outside });
    await fireEvent.pointerUp(layer, { ...finger, ...inside });
    await expect(args.onOutside).not.toHaveBeenCalled();
    // The mouse's reaches what is under it: down outside, and up on the box.
    await fireEvent.pointerDown(layer, { pointerId: 4, button: 0, pointerType: "mouse", ...outside });
    await fireEvent.pointerUp(dialog, { pointerId: 4, button: 0, pointerType: "mouse", ...inside });
    await expect(args.onOutside).not.toHaveBeenCalled();

    // Down and up outside, with a finger and with the mouse.
    await fireEvent.pointerDown(layer, { ...finger, ...outside });
    await fireEvent.pointerUp(layer, { ...finger, ...outside });
    await expect(args.onOutside).toHaveBeenCalledTimes(1);
    const mouse = { pointerId: 3, button: 0, pointerType: "mouse" };
    await fireEvent.pointerDown(layer, { ...mouse, ...outside });
    await fireEvent.pointerUp(layer, { ...mouse, ...outside });
    await expect(args.onOutside).toHaveBeenCalledTimes(2);
    await expect(pressed).not.toHaveBeenCalled();
  },
};
