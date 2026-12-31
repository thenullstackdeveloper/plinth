import type { Meta, StoryObj } from "@storybook/react-vite";
import { expect, fireEvent, fn, within } from "storybook/test";

import type { TemplateQuestion } from "../adapters/panelApi";
import maxTheme from "../testing/fixtures/max-theme.json";
import { PanelFrame } from "../testing/PanelFrame";
import { SwitchDialog } from "./SwitchDialog";

const raid: TemplateQuestion = { id: 1, app: "Enshrouded", uses: "niebla/", onPanel: "niebla/", asked: "raid" };

/** Names of 80 letters, each told from the others by how it starts. */
const [APP, PANEL, ASKED] = ["GAMES", "RAIDS", "CALLS"].map((start) => start + " MAMMOTH WARBAND WOW MAIN".repeat(3));
const long: TemplateQuestion = { id: 2, app: APP, uses: PANEL, onPanel: PANEL, asked: ASKED };

const meta = {
  title: "Components/SwitchDialog",
  component: SwitchDialog,
  // A docs page with the description of the component and of each prop.
  tags: ["autodocs"],
  args: { question: raid, onAnswer: fn() },
  decorators: [
    // In the app the panel is the window, so the fixed layer covers the
    // panel; here the frame of the window's size holds it.
    (Story) => (
      <div style={{ contain: "layout", width: "100%", height: "100%" }}>
        <Story />
      </div>
    ),
  ],
} satisfies Meta<typeof SwitchDialog>;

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

/** The colours Chromium paints `el` with. */
function coloursOf(el: HTMLElement): { background: string; text: string } {
  const style = getComputedStyle(el);
  return { background: style.backgroundColor, text: style.color };
}

/** What is seen of a text of the dialog. */
interface Seen {
  text: string;
  /** All its letters are seen. */
  whole: boolean;
  /** How many of its lines are seen: 1.5 is one and half of the next. */
  lines: number;
  /** Dots end what is seen of it. */
  dots: boolean;
}

/** What is seen of each text of `dialog`, in their order, inside the boxes that cut it. */
function textsIn(dialog: HTMLElement): Seen[] {
  return [...dialog.querySelectorAll<HTMLElement>("*")]
    .filter((el) => [...el.childNodes].some((node) => node.nodeType === Node.TEXT_NODE && node.textContent?.trim() !== ""))
    .map((el) => {
      const { left, top, right, bottom } = el.getBoundingClientRect();
      const seen = { left, top, right, bottom };
      for (let outer = el.parentElement!; dialog.contains(outer); outer = outer.parentElement!) {
        if (getComputedStyle(outer).overflow === "visible") continue;
        const r = outer.getBoundingClientRect();
        seen.left = Math.max(seen.left, r.left + outer.clientLeft);
        seen.top = Math.max(seen.top, r.top + outer.clientTop);
        seen.right = Math.min(seen.right, r.left + outer.clientLeft + outer.clientWidth);
        seen.bottom = Math.min(seen.bottom, r.top + outer.clientTop + outer.clientHeight);
      }
      const style = getComputedStyle(el);
      const line = parseFloat(style.lineHeight);
      // The box of all its letters, also of those that the dots take the place of.
      const range = document.createRange();
      range.selectNodeContents(el);
      const letters = range.getBoundingClientRect();
      // The letters of some fonts, as those of Segoe UI, are taller than their line.
      const down = 2 + Math.max(0, (range.getClientRects()[0].height - line) / 2);
      const whole =
        letters.left >= seen.left - 0.5 &&
        letters.right <= seen.right + 0.5 &&
        letters.top >= seen.top - down &&
        letters.bottom <= seen.bottom + down;
      const lines = Math.round(((seen.bottom - seen.top) / line) * 20) / 20;
      // The dots are at the end of the last line allowed, so they are seen only if that line is.
      const clamp = style.webkitLineClamp;
      const dots =
        style.overflowX === "hidden" &&
        (clamp === "none" ? style.textOverflow === "ellipsis" && style.whiteSpace === "nowrap" : lines === Number(clamp));
      return { text: el.textContent ?? "", whole, lines, dots };
    });
}

/** The texts of `dialog` that are not whole. */
const cutIn = (dialog: HTMLElement) => textsIn(dialog).filter(({ whole }) => !whole);

const buttonsOf = (dialog: HTMLElement) => within(dialog).getAllByRole("button");

export const Default: Story = {
  name: "Default",
  play: async ({ args, canvas, canvasElement }) => {
    await atRest(canvasElement);
    const dialog = canvas.getByRole("alertdialog", { name: "Change to `raid`?" });
    await expect(dialog).toHaveAttribute("aria-modal", "true");
    await expect(dialog).toHaveAccessibleDescription("Enshrouded uses `niebla/`.");
    // Keep first, then Change.
    const buttons = buttonsOf(dialog);
    await expect(buttons.map((b) => b.textContent)).toEqual(["Keep `niebla/`", "Change"]);
    // Every word is read: neither the names nor the buttons are cut.
    await expect(cutIn(dialog)).toEqual([]);
    // It does not take the focus: the panel never does.
    await expect(dialog.contains(document.activeElement)).toBe(false);
    // The same box as the quit dialog's: `color.sidebar.background` #191b26 and
    // `color.button.text.rest` #e6e8f0.
    await expect(coloursOf(dialog)).toEqual({ background: "rgb(25, 27, 38)", text: "rgb(230, 232, 240)" });
    // Change ends nothing, so it has not the fixed red of Quit, #b23a48.
    await expect(coloursOf(buttons[1]).background).not.toBe("rgb(178, 58, 72)");
    // The layer covers the whole frame, over the template error card's layer.
    const layer = dialog.parentElement!;
    await expect(placeOf(layer)).toEqual(placeOf(layer.closest<HTMLElement>(".panel")!));
    await expect(getComputedStyle(layer).zIndex).toBe("2");
    for (const button of buttons) {
      await expectInside(button, dialog);
      const b = button.getBoundingClientRect();
      await expect(b.height).toBeGreaterThanOrEqual(64);
      await expect(b.width).toBeGreaterThanOrEqual(64);
    }
    // Shown, not answered.
    await expect(args.onAnswer).not.toHaveBeenCalled();
  },
};

export const InSpanish: Story = {
  name: "In Spanish",
  parameters: { language: "es" },
  play: async ({ canvas, canvasElement }) => {
    await atRest(canvasElement);
    const dialog = canvas.getByRole("alertdialog", { name: "¿Cambiar a `raid`?" });
    await expect(dialog).toHaveAccessibleDescription("Enshrouded usa `niebla/`.");
    await expect(buttonsOf(dialog).map((b) => b.textContent)).toEqual(["Conservar `niebla/`", "Cambiar"]);
    await expect(cutIn(dialog)).toEqual([]);
  },
};

export const AfterAChange: Story = {
  name: "After a change",
  // The panel has not the application's own any more: Keep names the one that is there.
  args: { question: { ...raid, onPanel: "work" } },
  play: async ({ canvas, canvasElement }) => {
    await atRest(canvasElement);
    const dialog = canvas.getByRole("alertdialog", { name: "Change to `raid`?" });
    await expect(dialog).toHaveAccessibleDescription("Enshrouded uses `niebla/`.");
    await expect(buttonsOf(dialog).map((b) => b.textContent)).toEqual(["Keep `work`", "Change"]);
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
    const dialog = canvas.getByRole("alertdialog", { name: "Change to `raid`?" });
    // The innermost frame, the one with the max theme: 900×300.
    const frame = dialog.closest<HTMLElement>(".panel")!;
    await expect([placeOf(frame).width, placeOf(frame).height]).toEqual([900, 300]);
    // Its letters stop growing at 24px, so everything is read. Before, the largest letters
    // did not fit and the text could be cut.
    await expect(cutIn(dialog)).toEqual([]);
    // The box stays inside the window.
    await expectInside(dialog, frame);
    await expect(buttonsOf(dialog)).toHaveLength(2);
    for (const button of buttonsOf(dialog)) {
      await expectInside(button, dialog);
      const b = button.getBoundingClientRect();
      await expect(b.height).toBeGreaterThanOrEqual(96);
      await expect(b.width).toBeGreaterThanOrEqual(96);
    }
  },
};

/** What the dialog of `long` measures in a window: its smallest button and the gap between the two, in px, and how many lines are seen of its texts. */
interface LongSizes {
  button: number;
  gap: number;
  /** Of the question, of the text, of Keep and of Change. */
  lines: number[];
}

/** The dialog of `long`: its names are whole for who hears it, and what is not whole on screen ends in dots, never inside a line. */
async function expectLongNames(canvasElement: HTMLElement, sizes: LongSizes): Promise<void> {
  await atRest(canvasElement);
  await expect([APP, PANEL, ASKED].map((name) => name.length)).toEqual([80, 80, 80]);
  const dialog = within(canvasElement).getByRole("alertdialog", { name: `Change to \`${ASKED}\`?` });
  await expect(dialog).toHaveAccessibleDescription(`${APP} uses \`${PANEL}\`.`);
  const keep = within(dialog).getByRole("button", { name: `Keep \`${PANEL}\`` });
  const change = within(dialog).getByRole("button", { name: "Change" });

  const frame = dialog.closest<HTMLElement>(".panel")!;
  await expectInside(dialog, frame);
  for (const button of [keep, change]) {
    await expectInside(button, dialog);
    const b = button.getBoundingClientRect();
    await expect(b.height).toBeGreaterThanOrEqual(sizes.button);
    await expect(b.width).toBeGreaterThanOrEqual(sizes.button);
  }

  // Whole lines, as many as there is room for. Before, dots were taken as good without
  // looking whether they were seen, and with the largest type a line could be cut in half.
  const texts = textsIn(dialog);
  await expect(texts.map(({ lines }) => lines)).toEqual(sizes.lines);
  await expect(texts.filter(({ whole, dots }) => !whole && !dots)).toEqual([]);
  // The names are longer than their room: the text and Keep are among what the dots end.
  await expect(cutIn(dialog).map(({ text }) => text)).toEqual(
    expect.arrayContaining([`${APP} uses \`${PANEL}\`.`, `Keep \`${PANEL}\``]),
  );

  // The two are as wide as each other and, with their gap, as the inside of the box.
  const [k, c] = [keep.getBoundingClientRect(), change.getBoundingClientRect()];
  await expect(c.width).toBeCloseTo(k.width, 0);
  await expect(c.left - k.right).toBeCloseTo(sizes.gap, 0);
  const { paddingLeft, paddingRight } = getComputedStyle(dialog);
  const inner = dialog.clientWidth - parseFloat(paddingLeft) - parseFloat(paddingRight);
  await expect(k.width + sizes.gap + c.width).toBeCloseTo(inner, 0);
  // The box leaves 8px to each side of the window.
  await expect(placeOf(dialog).width).toBeCloseTo(placeOf(frame).width - 16, 0);
}

export const LongNames: Story = {
  name: "80-letter names",
  args: { question: long },
  play: ({ canvasElement }) => expectLongNames(canvasElement, { button: 64, gap: 8, lines: [2, 1, 2, 1] }),
};

export const LongNamesWithTheMaxTheme: Story = {
  tags: ["!dev", "!autodocs"],
  args: { question: long },
  decorators: MaxTheme.decorators,
  play: ({ canvasElement }) => expectLongNames(canvasElement, { button: 96, gap: 16, lines: [2, 1, 2, 1] }),
};

export const LongNamesInTheTightestWindow: Story = {
  tags: ["!dev", "!autodocs"],
  args: { question: long },
  // The lowest window with the second line of the text and the middle size: with the max theme
  // the box is 7px lower than its room.
  decorators: [
    (Story) => (
      <PanelFrame theme={maxTheme} size={{ width: 900, height: 375 }}>
        <Story />
      </PanelFrame>
    ),
  ],
  play: async ({ canvasElement }) => {
    await expectLongNames(canvasElement, { button: 96, gap: 20, lines: [2, 2, 2, 1] });
    const dialog = within(canvasElement).getByRole("alertdialog");
    // 375px less the 8px above and below.
    await expect(placeOf(dialog).height).toBeLessThanOrEqual(359);
  },
};

export const EachButtonAnswers: Story = {
  tags: ["!dev", "!autodocs"],
  play: async ({ args, canvas, userEvent }) => {
    await userEvent.click(canvas.getByRole("button", { name: "Keep `niebla/`" }));
    await expect(args.onAnswer).toHaveBeenCalledTimes(1);
    await expect(args.onAnswer).toHaveBeenLastCalledWith(false);
    await userEvent.click(canvas.getByRole("button", { name: "Change" }));
    await expect(args.onAnswer).toHaveBeenCalledTimes(2);
    await expect(args.onAnswer).toHaveBeenLastCalledWith(true);
  },
};

export const OutsideKeeps: Story = {
  tags: ["!dev", "!autodocs"],
  play: async ({ args, canvas }) => {
    const layer = canvas.getByRole("alertdialog", { name: "Change to `raid`?" }).parentElement!;
    const { left, top } = layer.getBoundingClientRect();
    const finger = { pointerId: 1, button: 0, pointerType: "touch", clientX: left + 5, clientY: top + 5 };
    await fireEvent.pointerDown(layer, finger);
    await expect(args.onAnswer).not.toHaveBeenCalled();
    await fireEvent.pointerUp(layer, finger);
    await expect(args.onAnswer).toHaveBeenCalledTimes(1);
    await expect(args.onAnswer).toHaveBeenCalledWith(false);
  },
};

export const ALiftFromBeforeAnswersNothing: Story = {
  tags: ["!dev", "!autodocs"],
  play: async ({ args, canvas }) => {
    const dialog = canvas.getByRole("alertdialog", { name: "Change to `raid`?" });
    // A pointer that was down before the question came lifts on each part of it, and its click follows.
    for (const target of [dialog.parentElement!, dialog, ...buttonsOf(dialog)]) {
      const r = target.getBoundingClientRect();
      const at = { clientX: r.left + 5, clientY: r.top + 5 };
      await fireEvent.pointerUp(target, { pointerId: 1, button: 0, pointerType: "mouse", ...at });
      await fireEvent.click(target, { detail: 1, ...at });
    }
    await expect(args.onAnswer).not.toHaveBeenCalled();
  },
};
