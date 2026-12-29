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

/**
 * The parts of `dialog` with a text of their own that is not whole across, or down too with `down`,
 * and whether dots say so.
 */
function cutIn(dialog: HTMLElement, down = true): { text: string; dots: boolean }[] {
  return [dialog, ...dialog.querySelectorAll<HTMLElement>("*")]
    .filter((el) => [...el.childNodes].some((node) => node.nodeType === Node.TEXT_NODE && node.textContent?.trim() !== ""))
    .filter((el) => el.scrollWidth > el.clientWidth || (down && el.scrollHeight > el.clientHeight + 1))
    .map((el) => {
      const { textOverflow, webkitLineClamp, overflowX } = getComputedStyle(el);
      const dots = overflowX === "hidden" && (textOverflow === "ellipsis" || webkitLineClamp !== "none");
      return { text: el.textContent ?? "", dots };
    });
}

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
    // The box stays inside the window: if it must, the text is cut, never the buttons.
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

/** The dialog of `long`: its names are whole for who hears it, and what is not whole on screen ends in dots. */
async function expectLongNames(canvasElement: HTMLElement, buttonMin: number): Promise<void> {
  await atRest(canvasElement);
  await expect([APP, PANEL, ASKED].map((name) => name.length)).toEqual([80, 80, 80]);
  const dialog = within(canvasElement).getByRole("alertdialog", { name: `Change to \`${ASKED}\`?` });
  await expect(dialog).toHaveAccessibleDescription(`${APP} uses \`${PANEL}\`.`);
  const keep = within(dialog).getByRole("button", { name: `Keep \`${PANEL}\`` });
  const change = within(dialog).getByRole("button", { name: "Change" });

  await expectInside(dialog, dialog.closest<HTMLElement>(".panel")!);
  for (const button of [keep, change]) {
    await expectInside(button, dialog);
    const b = button.getBoundingClientRect();
    await expect(b.height).toBeGreaterThanOrEqual(buttonMin);
    await expect(b.width).toBeGreaterThanOrEqual(buttonMin);
  }
  // Neither lies over the other.
  await expect(keep.getBoundingClientRect().right).toBeLessThanOrEqual(change.getBoundingClientRect().left);
  // With the largest type there is not height for all of it, as in the quit dialog.
  await expect(cutIn(dialog, buttonMin === 64).filter(({ dots }) => !dots)).toEqual([]);
}

export const LongNames: Story = {
  name: "80-letter names",
  args: { question: long },
  play: ({ canvasElement }) => expectLongNames(canvasElement, 64),
};

export const LongNamesWithTheMaxTheme: Story = {
  tags: ["!dev", "!autodocs"],
  args: { question: long },
  decorators: MaxTheme.decorators,
  play: ({ canvasElement }) => expectLongNames(canvasElement, 96),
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
