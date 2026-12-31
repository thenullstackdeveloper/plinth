import type { Meta, StoryObj } from "@storybook/react-vite";
import { expect, fn, within } from "storybook/test";

import type { ThemeVars } from "../adapters/panelApi";
import maxTheme from "../testing/fixtures/max-theme.json";
import defaultTheme from "../testing/fixtures/themes/default.json";
import { PanelFrame } from "../testing/PanelFrame";
import { saying } from "../testing/saying";
import { TemplateErrorCard } from "./TemplateErrorCard";

/** A window of the panel, in `parameters.frames`: its size, 900×300 unless it says otherwise, and its theme. */
interface Frame {
  size?: { width: number; height: number };
  theme?: ThemeVars;
}

const message = "components `a` and `b` share a cell on page 0";

const meta = {
  title: "Components/TemplateErrorCard",
  component: TemplateErrorCard,
  // A docs page with the description of the component and of each prop.
  tags: ["autodocs"],
  args: { error: { name: "broken", message, original: null }, onClose: fn() },
  // In its layer, as `App` puts it: the card is sized from it. A story in windows of its own has one of each.
  decorators: [
    (Story, { parameters }) => {
      const inLayer = (
        <div className="template-error-layer">
          <Story />
        </div>
      );
      const frames = parameters.frames as Frame[] | undefined;
      if (frames === undefined) return inLayer;
      return (
        // Not in the row of the frame around it, which would make them narrower.
        <div style={{ flex: "none" }}>
          {frames.map((frame, index) => (
            <PanelFrame key={index} {...frame}>
              {inLayer}
            </PanelFrame>
          ))}
        </div>
      );
    },
  ],
} satisfies Meta<typeof TemplateErrorCard>;

export default meta;
type Story = StoryObj<typeof meta>;

const closeOf = (card: HTMLElement) => within(card).getByRole("button");
const reasonOf = (card: HTMLElement) => card.querySelector<HTMLElement>(".template-error-card__reason")!;

/** `inner` is whole inside `outer`. */
async function expectInside(inner: Element, outer: Element): Promise<void> {
  const [i, o] = [inner.getBoundingClientRect(), outer.getBoundingClientRect()];
  await expect(i.left).toBeGreaterThanOrEqual(o.left);
  await expect(i.top).toBeGreaterThanOrEqual(o.top);
  await expect(i.right).toBeLessThanOrEqual(o.right);
  await expect(i.bottom).toBeLessThanOrEqual(o.bottom);
}

/** Each word of `text`, alone: the reason keeps its spaces, and the one that ends a line may hang out of it. */
function wordsOf(text: HTMLElement): Range[] {
  const nodes = document.createTreeWalker(text, NodeFilter.SHOW_TEXT);
  const words: Range[] = [];
  while (nodes.nextNode()) {
    const node = nodes.currentNode;
    for (const word of node.textContent!.matchAll(/\S+/g)) {
      const range = document.createRange();
      range.setStart(node, word.index);
      range.setEnd(node, word.index + word[0].length);
      words.push(range);
    }
  }
  return words;
}

/** The card is whole in its window, Close is whole in the card, and so is every letter of the title and of the reason. */
async function expectWhole(card: HTMLElement): Promise<void> {
  await expectInside(card, card.closest(".panel")!);
  await expectInside(closeOf(card), card);
  const cut = [...card.querySelectorAll("p")].filter((text) => {
    const { lineHeight } = getComputedStyle(text);
    return wordsOf(text).some((word) => {
      const letters = word.getBoundingClientRect();
      // The letters of some fonts, as those of Segoe UI, are taller than their line.
      const down = 2 + Math.max(0, (word.getClientRects()[0].height - parseFloat(lineHeight)) / 2);
      for (let box: HTMLElement = text; ; box = box.parentElement!) {
        const { left, top, right, bottom } = box.getBoundingClientRect();
        const clips = box === card || getComputedStyle(box).overflow !== "visible";
        const isOut = letters.left < left - 0.5 || letters.right > right + 0.5 || letters.top < top - down || letters.bottom > bottom + down;
        if (clips && isOut) return true;
        if (box === card) return false;
      }
    });
  });
  await expect(cut.map((text) => text.textContent)).toEqual([]);
  const reason = reasonOf(card);
  await expect([reason.scrollHeight, reason.scrollWidth]).toEqual([reason.clientHeight, reason.clientWidth]);
}

/** Close is at the right of the title and of the reason, and not under them. */
async function expectCloseBeside(card: HTMLElement): Promise<void> {
  const close = closeOf(card).getBoundingClientRect();
  for (const text of [card.querySelector(".template-error-card__title")!, reasonOf(card)]) {
    await expect(text.getBoundingClientRect().right).toBeLessThanOrEqual(close.left);
  }
  await expect(close.top).toBeLessThan(reasonOf(card).getBoundingClientRect().bottom);
}

/** The sizes of the card, in px: how tall Close is, its letters and those of the reason, how wide it is and its padding. */
interface Sizes {
  close: number;
  text: number;
  width: number;
  pad: number;
}

/** `card` has `sizes`, 8px under the top of its window. */
async function expectSizes(card: HTMLElement, sizes: Sizes): Promise<void> {
  const close = closeOf(card);
  const label = within(close).getByText(close.textContent!);
  const message = card.querySelector(".template-error-card__message")!;
  const { paddingTop, paddingLeft } = getComputedStyle(card);
  const { top, width } = card.getBoundingClientRect();
  await expect({
    close: Math.round(close.getBoundingClientRect().height * 10) / 10,
    text: [message, label].map((text) => getComputedStyle(text).fontSize),
    // The theme's lines do not count, as in the dialogs.
    line: parseFloat(getComputedStyle(message).lineHeight),
    width,
    pad: [paddingTop, paddingLeft],
    top: top - card.closest(".panel")!.getBoundingClientRect().top,
  }).toEqual({
    close: sizes.close,
    text: [`${sizes.text}px`, `${sizes.text}px`],
    line: sizes.text * 1.25,
    width: sizes.width,
    pad: [`${sizes.pad}px`, `${sizes.pad}px`],
    top: 8,
  });
}

export const Default: Story = {
  name: "Default",
  play: async ({ canvas }) => {
    const alert = canvas.getByRole("alert");
    await expect(alert).toHaveTextContent("broken did not load");
    await expect(alert).toHaveTextContent("components a and b share a cell on page 0");
    await expect([...alert.querySelectorAll("code")].map((name) => name.textContent)).toEqual(["broken", "a", "b"]);
    await expect(within(alert).getByRole("button", { name: "Close" })).toBeVisible();
    // It does not take the focus: the panel never does.
    await expect(alert.contains(document.activeElement)).toBe(false);
    // The card reads on the panel's tokens: `color.sidebar.background` #191b26
    // and `color.button.text.rest` #e6e8f0 in themes/default.json.
    const style = getComputedStyle(alert);
    await expect(style.backgroundColor).toBe("rgb(25, 27, 38)");
    await expect(style.color).toBe("rgb(230, 232, 240)");
    // The smallest of the three sizes of the dialogs, in the panel's own window, 900×300.
    await expectSizes(alert, { close: 64, text: 16, width: 560, pad: 16 });
    await expectCloseBeside(alert);
    await expectWhole(alert);
  },
};

export const InSpanish: Story = {
  name: "In Spanish",
  parameters: { language: "es" },
  args: {
    error: {
      name: "broken",
      message: "falta `id` en `/pages/0`",
      original: 'the template does not satisfy the schema at `/pages/0`: "id" is a required property',
    },
  },
  play: async ({ canvas }) => {
    const alert = canvas.getByRole("alert");
    await expect(alert).toHaveTextContent("broken no se cargó");
    // The reason is in Spanish, and under it, smaller, the original in English.
    await expect(within(alert).getByText(saying("falta id en /pages/0"))).toBeVisible();
    const original = alert.querySelector('[lang="en"]')!;
    await expect(original).toHaveTextContent('the template does not satisfy the schema at /pages/0: "id" is a required property');
    await expect(original).toBeVisible();
    await expect(within(alert).getAllByRole("button").map((b) => b.textContent)).toEqual(["Cerrar"]);
  },
};

/** One that was deleted with the settings closed by the time it ended: nobody else says it. */
export const NotAllDeleted: Story = {
  args: {
    error: { name: "raid", message: "applications.json could not be written: the disk is full.", original: null, deleting: ["Notepad", "V Rising"] },
  },
  play: async ({ canvas }) => {
    const alert = canvas.getByRole("alert");
    await expect(alert).toHaveTextContent("Delete raid");
    await expect(alert).not.toHaveTextContent("did not load");
    await expect(alert).toHaveTextContent("these applications still have it: Notepad, V Rising. applications.json could not be written: the disk is full.");
  },
};

/** One that could not be: why says already which one it is. */
export const NotDeleted: Story = {
  tags: ["!dev", "!autodocs"],
  args: { error: { name: "raid", message: "`raid` could not be deleted: it is still there", original: null, deleting: [] } },
  play: async ({ canvas }) => {
    const alert = canvas.getByRole("alert");
    await expect(alert).toHaveTextContent("Delete raid");
    await expect(alert).toHaveTextContent("raid could not be deleted: it is still there");
    await expect(alert).not.toHaveTextContent("The template is deleted");
  },
};

export const CloseCallsOnClose: Story = {
  tags: ["!dev", "!autodocs"],
  play: async ({ args, canvas, userEvent }) => {
    await expect(args.onClose).not.toHaveBeenCalled();
    await userEvent.click(canvas.getByRole("button", { name: "Close" }));
    await expect(args.onClose).toHaveBeenCalledTimes(1);
  },
};

/**
 * A finger's lift closes it, with no click after it: on a Windows touch
 * screen the first tap after a swipe brings no click, as every panel button
 * knows (they all press as the pointer lifts).
 */
export const AFingerLiftCloses: Story = {
  tags: ["!dev", "!autodocs"],
  play: async ({ args, canvas }) => {
    const close = canvas.getByRole("button", { name: "Close" });
    const at = close.getBoundingClientRect();
    const point = { clientX: at.left + at.width / 2, clientY: at.top + at.height / 2 };
    const pointer = { pointerId: 7, pointerType: "touch", isPrimary: true, button: 0, bubbles: true, ...point };
    close.dispatchEvent(new PointerEvent("pointerdown", { ...pointer, buttons: 1 }));
    close.dispatchEvent(new PointerEvent("pointerup", { ...pointer, buttons: 0 }));
    await expect(args.onClose).toHaveBeenCalledTimes(1);
  },
};

export const OnATouchScreen: Story = {
  name: "Touch screen",
  parameters: { window: "display" },
  play: async ({ canvas }) => {
    const card = canvas.getByRole("alert");
    const { width, height } = card.closest(".panel")!.getBoundingClientRect();
    await expect([width, height]).toEqual([1920, 480]);
    // 1.5 times the smallest.
    await expectSizes(card, { close: 96, text: 24, width: 840, pad: 24 });
    await expectCloseBeside(card);
    await expectWhole(card);
  },
};

export const OnALargeMonitor: Story = {
  tags: ["!dev", "!autodocs"],
  parameters: { frames: [{ size: { width: 2560, height: 1440 } }] },
  play: async ({ canvas }) => {
    // No larger than on the touch screen.
    await expectSizes(canvas.getByRole("alert"), { close: 96, text: 24, width: 840, pad: 24 });
  },
};

export const MaxTheme: Story = {
  name: "Max theme",
  // The largest type, borders and padding a theme allows.
  parameters: { frames: [{ theme: maxTheme }] },
  play: async ({ canvas }) => {
    const card = canvas.getByRole("alert");
    const { width, height } = card.closest(".panel")!.getBoundingClientRect();
    await expect([width, height]).toEqual([900, 300]);
    await expectWhole(card);
    await expectCloseBeside(card);
    await expectSizes(card, { close: 96, text: 24, width: 560, pad: 24 });
  },
};

export const SmallLetters: Story = {
  tags: ["!dev", "!autodocs"],
  // The smallest letters a theme allows.
  parameters: { frames: [{ theme: { ...defaultTheme.vars, "--plinth-font-label-size": "12px" } }] },
  play: async ({ canvas }) => {
    // Never smaller than 16px.
    await expectSizes(canvas.getByRole("alert"), { close: 64, text: 16, width: 560, pad: 16 });
  },
};

export const SmallButtonLargeLetters: Story = {
  tags: ["!dev", "!autodocs"],
  // The smallest button a theme allows, with its largest letters.
  parameters: {
    frames: [{ theme: { ...defaultTheme.vars, "--plinth-size-button-min": "44px", "--plinth-font-label-size": "48px" } }],
  },
  play: async ({ canvas }) => {
    // Close has the room of two lines of 24px letters, at 1.2, and its border of 1px on each side, as the dialogs' buttons.
    await expectSizes(canvas.getByRole("alert"), { close: 59.6, text: 24, width: 560, pad: 16 });
  },
};

/** The card in an upright window: whole, with a reason that is not a narrow column, and Close under it if it has no room beside. */
async function expectUpright(card: HTMLElement): Promise<void> {
  await expectWhole(card);
  const [reason, close] = [reasonOf(card).getBoundingClientRect(), closeOf(card).getBoundingClientRect()];
  await expect(reason.width).toBeGreaterThanOrEqual(200);
  await expect(close.left >= reason.right || close.top >= reason.bottom).toBe(true);
}

export const Upright: Story = {
  name: "Upright",
  // Taller than the docs page has room for.
  tags: ["!autodocs"],
  parameters: { frames: [{ size: { width: 480, height: 1920 } }] },
  play: async ({ canvas }) => {
    const card = canvas.getByRole("alert");
    await expectUpright(card);
    // As tall as any, but too narrow to grow: all the width there is, less 8px on each side.
    await expectSizes(card, { close: 64, text: 16, width: 464, pad: 16 });
  },
};

export const UprightWithTheMaxTheme: Story = {
  tags: ["!dev", "!autodocs"],
  parameters: { frames: [{ theme: maxTheme, size: { width: 480, height: 1920 } }] },
  play: async ({ canvas }) => {
    const card = canvas.getByRole("alert");
    await expectUpright(card);
    await expectSizes(card, { close: 96, text: 24, width: 464, pad: 24 });
  },
};

export const WithoutRoomBeside: Story = {
  tags: ["!dev", "!autodocs"],
  // Inside the card there are 248px: the 200px of the reason and a Close of 96px do not fit in a row.
  parameters: { frames: [{ theme: maxTheme, size: { width: 320, height: 1920 } }] },
  play: async ({ canvas }) => {
    const card = canvas.getByRole("alert");
    await expectUpright(card);
    await expect(closeOf(card).getBoundingClientRect().top).toBeGreaterThanOrEqual(reasonOf(card).getBoundingClientRect().bottom);
  },
};

/** Windows on each side of where a step starts, by their height and by their width, with the step each has: the dialogs' own. */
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
  parameters: { frames: STEP_EDGES.map(({ width, height }) => ({ size: { width, height } })) },
  play: async ({ canvas }) => {
    const sizes = canvas.getAllByRole("alert").map((card) => {
      const { width, height } = card.closest(".panel")!.getBoundingClientRect();
      return [width, height, closeOf(card).getBoundingClientRect().height, card.getBoundingClientRect().width];
    });
    // Never wider than the window, less 8px on each side.
    await expect(sizes).toEqual(
      STEP_EDGES.map(({ width, height, scale }) => [width, height, 64 * scale, Math.min(560 * scale, width - 16)]),
    );
  },
};

/** Windows with the width of Close, its distance to the words, and the size of the title: the dialogs' own. */
const CLOSE_AND_TITLE = [
  { theme: defaultTheme.vars, width: 900, height: 300, close: 128, gap: 12, title: 20, isBeside: true },
  { theme: defaultTheme.vars, width: 1920, height: 480, close: 192, gap: 18, title: 30, isBeside: true },
  { theme: maxTheme, width: 900, height: 300, close: 240, gap: 12, title: 30, isBeside: true },
  // The narrowest window with 200px for the words beside Close, with the largest type, and one narrower.
  { theme: maxTheme, width: 480, height: 1920, close: 192, gap: 12, title: 30, isBeside: true },
  { theme: maxTheme, width: 479, height: 1920, close: 191.6, gap: 12, title: 30, isBeside: false },
];

export const CloseAndTheTitle: Story = {
  tags: ["!dev", "!autodocs"],
  parameters: { frames: CLOSE_AND_TITLE.map(({ theme, width, height }) => ({ theme, size: { width, height } })) },
  play: async ({ canvas }) => {
    const round = (px: number) => Math.round(px * 10) / 10;
    const sizes = canvas.getAllByRole("alert").map((card) => {
      const [close, words] = [closeOf(card).getBoundingClientRect(), card.querySelector(".template-error-card__words")!.getBoundingClientRect()];
      const title = card.querySelector(".template-error-card__title")!;
      const isBeside = close.top < words.bottom;
      return {
        close: round(close.width),
        gap: round(isBeside ? close.left - words.right : close.top - words.bottom),
        title: parseFloat(getComputedStyle(title).fontSize),
        toReason: round(reasonOf(card).getBoundingClientRect().top - title.getBoundingClientRect().bottom),
        corner: getComputedStyle(card).borderTopLeftRadius,
        isBeside,
        // The words are in the middle of their room, as much over them as under.
        offMiddle: round(title.getBoundingClientRect().top - words.top - (words.bottom - reasonOf(card).getBoundingClientRect().bottom)),
        // In the corner of the card, whether it is beside the words or under them.
        toCorner: [card.getBoundingClientRect().right - close.right, card.getBoundingClientRect().bottom - close.bottom].map(round),
      };
    });
    await expect(sizes).toEqual(
      CLOSE_AND_TITLE.map(({ theme, close, gap, title, isBeside }, index) => {
        const inner = theme === maxTheme ? 24 + 4 : [16, 24][index] + 1;
        const corner = `${Math.min(parseFloat(theme["--plinth-size-button-radius"]), 24)}px`;
        return { close, gap, title, toReason: 4, corner, isBeside, offMiddle: 0, toCorner: [inner, inner] };
      }),
    );
  },
};
