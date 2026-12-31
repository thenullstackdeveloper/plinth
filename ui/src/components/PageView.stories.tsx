import type { Meta, StoryObj } from "@storybook/react-vite";
import { invoke } from "@tauri-apps/api/core";
import { type ComponentProps, useState } from "react";
import { expect, mocked, waitFor } from "storybook/test";

import type { ComponentDto, Effects, MotionMode, NavTransition, PageDto, ThemeVars } from "../adapters/panelApi";
import { usePanelStore } from "../store/panelStore";
import {
  component,
  hidingLabel,
  holdComponent,
  inRow,
  spanning,
  viewWith,
  withIcon,
  withImage,
  withLongPress,
} from "../testing/views";
import { PageView } from "./PageView";
import { Panel } from "./Panel";

const volumeUp = component("volume_up", "Volume up");
const browser = component("browser", "Browser");

/** A page of `components` on a grid of `rows` × `cols`, with no background. */
function pageOf(components: ComponentDto[], rows = 1, cols = 1): PageDto {
  return { components, rows, cols };
}

/** The surface Motion drags: the inner layer of the page. */
function surface(canvasElement: HTMLElement): HTMLElement {
  const el = canvasElement.querySelector<HTMLElement>(".page-surface");
  if (!el) throw new Error("no .page-surface");
  return el;
}

const meta = {
  title: "Views/PageView",
  component: PageView,
  args: {
    page: pageOf([volumeUp]),
    viewKey: "root/p0",
    generation: 1,
    change: "none",
    // `Medium` keys, 80px, in the 900×300 window, with `Fixed keys`.
    grid: { cols: 8, rows: 3, keySize: 80, mode: "fixed" },
    canSwipe: true,
    transitionMs: 200,
    motion: "always",
    // What Rust sends before the user chooses.
    locked: false,
    mouseGuard: true,
  },
  beforeEach: () => {
    // A press needs the view it was made on.
    usePanelStore.setState({ ...usePanelStore.getInitialState(), view: viewWith([[volumeUp]]) }, true);
    mocked(invoke).mockResolvedValue(viewWith([[volumeUp]]));
  },
} satisfies Meta<typeof PageView>;

export default meta;
type Story = StoryObj<typeof meta>;

export const PressSendsTheComponent: Story = {
  tags: ["!dev", "!autodocs"],
  // The store already holds another view: the page presses with the key it was drawn for.
  beforeEach: () => {
    usePanelStore.setState({ view: viewWith([[volumeUp], [browser]], { at: 1 }) });
  },
  play: async ({ canvas, userEvent }) => {
    await userEvent.click(canvas.getByRole("button", { name: "Volume up" }));
    await expect(invoke).toHaveBeenCalledWith("press", { componentId: "volume_up", viewKey: "root/p0" });
  },
};

/** A button of the page that keeps the mouse off the panel or lets it in. */
const pageMouse = { ...component("mouse", "Mouse", { row: 0, col: 1 }), actionKind: "app", appAction: "toggle_mouse_guard" } satisfies ComponentDto;

export const MouseKeptOff: Story = {
  tags: ["!dev", "!autodocs"],
  args: { page: pageOf([volumeUp, pageMouse], 1, 2), mouseGuard: true },
  play: async ({ canvas }) => {
    await expect(canvas.getByRole("button", { name: "Mouse" })).toHaveAttribute("aria-pressed", "true");
    // Only a toggle says whether it is pressed.
    await expect(canvas.getByRole("button", { name: "Volume up" })).not.toHaveAttribute("aria-pressed");
  },
};

export const MouseLetIn: Story = {
  tags: ["!dev", "!autodocs"],
  args: { page: pageOf([volumeUp, pageMouse], 1, 2), mouseGuard: false },
  play: async ({ canvas }) => {
    await expect(canvas.getByRole("button", { name: "Mouse" })).toHaveAttribute("aria-pressed", "false");
  },
};

/** A button of the page that locks the panel. */
const pageLock = { ...component("lock", "Lock", { row: 0, col: 0 }), actionKind: "app", appAction: "toggle_lock" } satisfies ComponentDto;

export const ALockOnAPageShowsOn: Story = {
  tags: ["!dev", "!autodocs"],
  args: { page: pageOf([pageLock, { ...pageMouse, col: 1 }, { ...volumeUp, col: 2 }], 1, 3), locked: true, mouseGuard: false, canSwipe: false },
  play: async ({ canvas, canvasElement }) => {
    await Promise.all(canvasElement.getAnimations({ subtree: true }).map((one) => one.finished));
    const button = canvas.getByRole("button", { name: "Lock" });
    await expect(button).toHaveAttribute("aria-pressed", "true");
    // As in the sidebar: `color.button.background.toggled` #e0b05c and `color.button.text.toggled` #15161e.
    await expect(getComputedStyle(button).backgroundColor).toBe("rgb(224, 176, 92)");
    await expect(getComputedStyle(button).color).toBe("rgb(21, 22, 30)");
    await expect(canvas.getByRole("button", { name: "Mouse" })).toHaveAttribute("aria-pressed", "false");
    await expect(canvas.getByRole("button", { name: "Volume up" })).not.toHaveAttribute("aria-pressed");
  },
};

export const ALockOnAPageShowsOff: Story = {
  tags: ["!dev", "!autodocs"],
  args: { page: pageOf([pageLock]), locked: false },
  play: async ({ canvas }) => {
    await expect(canvas.getByRole("button", { name: "Lock" })).toHaveAttribute("aria-pressed", "false");
  },
};

export const LabelFallsBackToId: Story = {
  tags: ["!dev", "!autodocs"],
  args: { page: pageOf([component("volume_up", null)]) },
  play: async ({ canvas }) => {
    await expect(canvas.getByRole("button", { name: "volume_up" })).toBeVisible();
  },
};

export const Locked: Story = {
  tags: ["!dev", "!autodocs"],
  // Locked, with a template that keeps the swipe locked: Rust says it cannot swipe.
  args: { canSwipe: false },
  play: async ({ canvasElement }) => {
    // Motion marks only the element it drags with `touch-action`.
    await expect(surface(canvasElement).style.touchAction).toBe("");
  },
};

export const Unlocked: Story = {
  tags: ["!dev", "!autodocs"],
  play: async ({ canvasElement }) => {
    await expect(surface(canvasElement).style.touchAction).toBe("pan-y");
  },
};

export const InSpanish: Story = {
  name: "In Spanish",
  parameters: { language: "es" },
  play: async ({ canvas, canvasElement }) => {
    await expect(canvas.getByRole("region", { name: "Página" })).toBe(canvasElement.querySelector(".page"));
  },
};

export const FixedKeysWithSlots: Story = {
  tags: ["!dev", "!autodocs"],
  args: { page: pageOf(inRow([volumeUp, browser]), 1, 2) },
  play: async ({ canvas, canvasElement }) => {
    // Two buttons, each a square key of 80px, side by side.
    const buttons = canvas.getAllByRole("button");
    await expect(buttons).toHaveLength(2);
    for (const button of buttons) {
      const key = button.getBoundingClientRect();
      await expect(key.width).toBeCloseTo(80, 1);
      await expect(key.height).toBeCloseTo(80, 1);
    }
    // The other 22 keys of the 8×3 grid are empty slots, the size of a key,
    // with a dashed outline and no role.
    const slots = [...canvasElement.querySelectorAll<HTMLElement>(".plinth-slot")];
    await expect(slots).toHaveLength(22);
    const slot = slots[0].getBoundingClientRect();
    await expect(slot.width).toBeCloseTo(80, 1);
    await expect(slot.height).toBeCloseTo(80, 1);
    const style = getComputedStyle(slots[0]);
    await expect(style.borderTopStyle).toBe("dashed");
    await expect(style.borderTopLeftRadius).toBe("10px");
    // `color.button.border` #626a90 (98/255, 106/255, 144/255) at 40 %, as
    // Chromium writes a `color-mix` in sRGB.
    await expect(style.borderTopColor).toBe("color(srgb 0.384314 0.415686 0.564706 / 0.4)");
  },
};

/** Where a button is drawn, by its accessible name. */
function rectOf(canvasElement: HTMLElement, name: string): DOMRect {
  const button = [...canvasElement.querySelectorAll("button")].find((b) => b.textContent === name);
  if (!button) throw new Error(`no button ${name}`);
  return button.getBoundingClientRect();
}

export const GridPlacement: Story = {
  name: "Grid",
  args: {
    page: pageOf([...inRow([component("a"), component("b"), component("c")]), component("d", "d", { row: 1, col: 2 })], 2, 3),
  },
  play: async ({ canvasElement }) => {
    const [a, b, c, d] = ["a", "b", "c", "d"].map((name) => rectOf(canvasElement, name));
    // The first row, left to right, in three columns.
    await expect(b.top).toBe(a.top);
    await expect(b.left).toBeGreaterThan(a.right);
    await expect(c.left).toBeGreaterThan(b.right);
    // `d` in the second row, under `c`.
    await expect(d.left).toBe(c.left);
    await expect(d.top).toBeGreaterThan(c.bottom);
  },
};

/** The button the story renders with this accessible name. */
function buttonOf(canvasElement: HTMLElement, name: string): HTMLElement {
  const button = [...canvasElement.querySelectorAll<HTMLElement>("button")].find((b) => b.textContent === name);
  if (!button) throw new Error(`no button ${name}`);
  return button;
}

export const TypographyFromTokens: Story = {
  tags: ["!dev", "!autodocs"],
  play: async ({ canvasElement }) => {
    const style = getComputedStyle(buttonOf(canvasElement, "Volume up"));
    // `font.label.size` 16px and `font.label.weight` 600 in themes/default.json.
    await expect(style.fontSize).toBe("16px");
    await expect(style.fontWeight).toBe("600");
    // `font.label.line-height` 1.2 and `font.label.family`.
    await expect(style.lineHeight).toBe(`${16 * 1.2}px`);
    await expect(style.fontFamily).toBe("system-ui, \"Segoe UI\", Roboto, sans-serif");
  },
};

export const ShapeAndColoursFromTokens: Story = {
  tags: ["!dev", "!autodocs"],
  play: async ({ canvasElement }) => {
    const style = getComputedStyle(buttonOf(canvasElement, "Volume up"));
    // `color.button.background.rest` #262a3b and `color.button.text.rest` #e6e8f0.
    await expect(style.backgroundColor).toBe("rgb(38, 42, 59)");
    await expect(style.color).toBe("rgb(230, 232, 240)");
    // `size.button.border-width` 1px of `color.button.border` #626a90, and `size.button.radius` 10px.
    await expect(style.borderTopWidth).toBe("1px");
    await expect(style.borderTopStyle).toBe("solid");
    await expect(style.borderTopColor).toBe("rgb(98, 106, 144)");
    await expect(style.borderTopLeftRadius).toBe("10px");
    // Made for a finger: no double-tap zoom, and a press shows within
    // `motion.press-feedback.duration` 80ms, its colour and, for `sink`, its scale.
    await expect(style.touchAction).toBe("manipulation");
    await expect(style.transitionProperty).toBe("background-color, transform");
    await expect(style.transitionDuration).toBe("0.08s, 0.08s");
  },
};

const LONG_LABEL = "A label far too long for any button of the panel to show all";

export const LongLabelEllipsis: Story = {
  tags: ["!dev", "!autodocs"],
  // Four buttons side by side, so each cell is narrower than the label.
  args: {
    page: pageOf(inRow([component("long", LONG_LABEL), component("b"), component("c"), component("d")]), 1, 4),
  },
  play: async ({ canvasElement }) => {
    await expect(LONG_LABEL).toHaveLength(60);
    const button = buttonOf(canvasElement, LONG_LABEL);
    const label = button.querySelector<HTMLElement>(".plinth-button__label");
    if (!label) throw new Error("no .plinth-button__label");
    const cell = button.getBoundingClientRect();
    const neighbour = buttonOf(canvasElement, "b").getBoundingClientRect();
    // The button keeps its cell, as wide as its neighbour's…
    await expect(cell.width).toBeCloseTo(neighbour.width, 1);
    // …and the label stays inside it on one line, cut with an ellipsis.
    const text = label.getBoundingClientRect();
    await expect(text.left).toBeGreaterThanOrEqual(cell.left);
    await expect(text.right).toBeLessThanOrEqual(cell.right);
    await expect(text.height).toBeCloseTo(16 * 1.2, 0);
    await expect(label.scrollWidth).toBeGreaterThan(label.clientWidth);
    // The ellipsis is painted, not laid out: it shows only on a box that
    // clips what it cuts.
    const style = getComputedStyle(label);
    await expect(style.textOverflow).toBe("ellipsis");
    await expect(style.overflowX).toBe("hidden");
  },
};

/** Two pages, Volume up then Browser; "Change view" shows Browser with `change` and `nextGeneration`. */
function Changing(props: ComponentProps<typeof PageView> & { change: NavTransition; nextGeneration?: number }) {
  const { change, nextGeneration, ...rest } = props;
  const [changed, setChanged] = useState(false);
  return (
    <>
      <button type="button" onClick={() => setChanged(true)}>
        Change view
      </button>
      {changed ? (
        <PageView
          {...rest}
          page={pageOf([browser])}
          viewKey="root/p1"
          change={change}
          generation={nextGeneration ?? props.generation}
        />
      ) : (
        <PageView {...rest} page={pageOf([volumeUp])} viewKey="root/p0" change="none" />
      )}
    </>
  );
}

export const PageChangeLastsTransitionMs: Story = {
  tags: ["!dev", "!autodocs"],
  // `motion.page-transition.duration` at its maximum, so it cannot pass for the old fixed 0.2s.
  args: { transitionMs: 400, change: "next" },
  render: (args) => <Changing {...args} />,
  play: async ({ canvas, canvasElement, userEvent }) => {
    await userEvent.click(canvas.getByRole("button", { name: "Change view" }));
    // The page leaving slides out and fades over the prop's duration: Motion
    // runs both as Web Animations, so their timing can be read.
    await waitFor(() => expect(canvasElement.getAnimations({ subtree: true }).length).toBeGreaterThan(0));
    const durations = canvasElement.getAnimations({ subtree: true }).map((a) => a.effect?.getTiming().duration);
    await expect(durations).toEqual(durations.map(() => 400));
    // Half-faded text would fail `axe`'s contrast: it runs on the page at rest.
    await settled(canvasElement);
  },
};

/** The `transform` of a page in its place, at its size. */
const STILL = "translateX(0%) scale(1)";

/** The `transform` values the running page animations go through. */
function animatedTransforms(canvasElement: HTMLElement): unknown[] {
  return canvasElement
    .getAnimations({ subtree: true })
    .flatMap((a) => (a.effect instanceof KeyframeEffect ? a.effect.getKeyframes() : []))
    .flatMap((frame) => ("transform" in frame ? [frame.transform] : []));
}

export const FadePageTransition: Story = {
  tags: ["!dev", "!autodocs"],
  args: { transition: "fade", change: "next" },
  render: (args) => <Changing {...args} />,
  play: async ({ canvas, canvasElement, userEvent }) => {
    await userEvent.click(canvas.getByRole("button", { name: "Change view" }));
    // Both pages fade, the leaving one out and the new one in…
    await waitFor(() => expect(canvasElement.querySelectorAll(".page-slide")).toHaveLength(2));
    await waitFor(() => expect(canvasElement.getAnimations({ subtree: true }).length).toBeGreaterThan(0));
    // …and neither moves: every transform it animates is the page's place.
    const transforms = animatedTransforms(canvasElement);
    await expect(transforms.filter((t) => t !== STILL)).toEqual([]);
    // The fade ends before the story's `axe` check: half-faded text would
    // fail its contrast, which is not the page at rest.
    await Promise.all(canvasElement.getAnimations({ subtree: true }).map((a) => a.finished));
    await waitFor(() => expect(canvasElement.querySelectorAll(".page-slide")).toHaveLength(1));
    await expect(getComputedStyle(partOf(canvasElement, ".page-slide")).opacity).toBe("1");
  },
};

export const NoPageTransition: Story = {
  tags: ["!dev", "!autodocs"],
  args: { transition: "none", change: "next" },
  render: (args) => <Changing {...args} />,
  play: async ({ canvas, canvasElement, userEvent }) => {
    const before = partOf(canvasElement, ".page-slide");
    await userEvent.click(canvas.getByRole("button", { name: "Change view" }));
    // Read at once, with no waiting: React renders a click's update before
    // the click resolves, so the new page has already replaced the old one,
    // a new element alone, with nothing animating.
    const slides = [...canvasElement.querySelectorAll(".page-slide")];
    await expect(slides).toHaveLength(1);
    await expect(slides[0]).not.toBe(before);
    await expect(canvasElement.getAnimations({ subtree: true })).toEqual([]);
    await expect(getComputedStyle(partOf(canvasElement, ".page-slide")).opacity).toBe("1");
    await expect(canvas.getByRole("button", { name: "Browser" })).toBeVisible();
  },
};

/** The `.page-slide` with the button labelled `label`. */
function slideWith(canvasElement: HTMLElement, label: string): HTMLElement {
  const slide = [...canvasElement.querySelectorAll<HTMLElement>(".page-slide")].find((el) =>
    [...el.querySelectorAll("button")].some((b) => b.textContent === label),
  );
  if (!slide) throw new Error(`no .page-slide with ${label}`);
  return slide;
}

/** The `transform` keyframes of the animations running on `el` itself, in order. */
function transformsOf(el: HTMLElement): unknown[] {
  return el
    .getAnimations()
    .flatMap((a) => (a.effect instanceof KeyframeEffect ? a.effect.getKeyframes() : []))
    .flatMap((frame) => ("transform" in frame ? [frame.transform] : []));
}

/** Until the change has ended: no animation left and the new page alone, so `axe` sees the page at rest. */
async function settled(canvasElement: HTMLElement): Promise<void> {
  await Promise.all(canvasElement.getAnimations({ subtree: true }).map((a) => a.finished));
  await waitFor(() => expect(canvasElement.querySelectorAll(".page-slide")).toHaveLength(1));
}

/**
 * The change `change` of Rust, with the slide of the template: Browser comes in
 * from `from` and Volume up leaves to the opposite side.
 */
function comesFrom(change: NavTransition, from: "right" | "left"): Story {
  const side = from === "right" ? 1 : -1;
  return {
    args: { change },
    render: (args) => <Changing {...args} />,
    play: async ({ canvas, canvasElement, userEvent }) => {
      await userEvent.click(canvas.getByRole("button", { name: "Change view" }));
      await waitFor(() => expect(canvasElement.querySelectorAll(".page-slide")).toHaveLength(2));
      const entering = slideWith(canvasElement, "Browser");
      const leaving = slideWith(canvasElement, "Volume up");
      await waitFor(() => expect(transformsOf(entering).length).toBeGreaterThan(0));
      await waitFor(() => expect(transformsOf(leaving).length).toBeGreaterThan(0));
      await expect(transformsOf(entering)[0]).toBe(`translateX(${side * 100}%) scale(1)`);
      await expect(transformsOf(leaving).at(-1)).toBe(`translateX(${-side * 100}%) scale(1)`);
      await settled(canvasElement);
    },
  };
}

export const NextComesFromTheRight: Story = { ...comesFrom("next", "right"), tags: ["!dev", "!autodocs"] };
export const PrevComesFromTheLeft: Story = { ...comesFrom("prev", "left"), tags: ["!dev", "!autodocs"] };

/** The `z-index` the browser computed for `el`. */
function layerOf(el: HTMLElement): number {
  return Number(getComputedStyle(el).zIndex);
}

/** How far a folder's page is from its full size while it zooms. */
const ZOOMED = "translateX(0%) scale(0.92)";

/**
 * The change `change` of Rust, with the slide of the template, as a zoom:
 * the page that zooms, Browser coming in for `in`, Volume up leaving for `out`,
 * goes between its full size and 0.92 on top of the other one.
 */
function zooms(change: NavTransition, way: "in" | "out"): Story {
  return {
    args: { change },
    render: (args) => <Changing {...args} />,
    play: async ({ canvas, canvasElement, userEvent }) => {
      await userEvent.click(canvas.getByRole("button", { name: "Change view" }));
      await waitFor(() => expect(canvasElement.querySelectorAll(".page-slide")).toHaveLength(2));
      const entering = slideWith(canvasElement, "Browser");
      const leaving = slideWith(canvasElement, "Volume up");
      const [zooming, under] = way === "in" ? [entering, leaving] : [leaving, entering];
      await waitFor(() => expect(transformsOf(zooming).length).toBeGreaterThan(0));
      // Read from its keyframes, not from its box half way through.
      const frames = transformsOf(zooming);
      await expect([frames[0], frames.at(-1)]).toEqual(way === "in" ? [ZOOMED, STILL] : [STILL, ZOOMED]);
      // On top of the other page while it zooms.
      await expect(layerOf(zooming)).toBeGreaterThan(layerOf(under));
      await settled(canvasElement);
    },
  };
}

// Into a folder and out of it: a zoom with the template's `slide`.
export const PushZoomsIn: Story = { ...zooms("push", "in"), tags: ["!dev", "!autodocs"] };
export const PopZoomsOut: Story = { ...zooms("pop", "out"), tags: ["!dev", "!autodocs"] };
export const ReplaceZoomsOut: Story = { ...zooms("replace", "out"), tags: ["!dev", "!autodocs"] };

export const PushFadesWithFade: Story = {
  tags: ["!dev", "!autodocs"],
  // With `fade`, a folder fades like a page: no zoom, no slide.
  args: { transition: "fade", change: "push" },
  render: (args) => <Changing {...args} />,
  play: async ({ canvas, canvasElement, userEvent }) => {
    await userEvent.click(canvas.getByRole("button", { name: "Change view" }));
    await waitFor(() => expect(canvasElement.querySelectorAll(".page-slide")).toHaveLength(2));
    await waitFor(() => expect(canvasElement.getAnimations({ subtree: true }).length).toBeGreaterThan(0));
    await expect(animatedTransforms(canvasElement).filter((t) => t !== STILL)).toEqual([]);
    const opacities = canvasElement
      .getAnimations({ subtree: true })
      .flatMap((a) => (a.effect instanceof KeyframeEffect ? a.effect.getKeyframes() : []))
      .flatMap((frame) => ("opacity" in frame ? [frame.opacity] : []));
    await expect(opacities.length).toBeGreaterThan(0);
    await settled(canvasElement);
  },
};

export const PushIsInstantWithNone: Story = {
  tags: ["!dev", "!autodocs"],
  // With `none`, a folder opens at once, like a page.
  args: { transition: "none", change: "push" },
  render: (args) => <Changing {...args} />,
  play: async ({ canvas, canvasElement, userEvent }) => {
    const watching = watch(canvasElement, 400);
    await userEvent.click(canvas.getByRole("button", { name: "Change view" }));
    await expect(await watching).toEqual({ mostSlides: 1, animated: false });
    await expect(canvas.getByRole("button", { name: "Browser" })).toBeVisible();
    await expect(getComputedStyle(partOf(canvasElement, ".page-slide")).opacity).toBe("1");
  },
};

/** What the page did over the next `ms` milliseconds: the most `.page-slide`s at once, and whether anything animated. */
async function watch(canvasElement: HTMLElement, ms: number): Promise<{ mostSlides: number; animated: boolean }> {
  const seen = { mostSlides: 0, animated: false };
  const sample = () => {
    seen.mostSlides = Math.max(seen.mostSlides, canvasElement.querySelectorAll(".page-slide").length);
    seen.animated ||= canvasElement.getAnimations({ subtree: true }).length > 0;
  };
  // Every DOM change as it happens, and every frame.
  const observer = new MutationObserver(sample);
  observer.observe(canvasElement, { childList: true, subtree: true });
  const end = performance.now() + ms;
  while (performance.now() < end) {
    sample();
    await new Promise((resolve) => requestAnimationFrame(resolve));
  }
  observer.disconnect();
  return seen;
}

export const NoneChangesInPlace: Story = {
  tags: ["!dev", "!autodocs"],
  // A new view with no change of place: the page is replaced where it is.
  args: { change: "none" },
  render: (args) => <Changing {...args} />,
  play: async ({ canvas, canvasElement, userEvent }) => {
    const before = partOf(canvasElement, ".page-slide");
    const watching = watch(canvasElement, 400);
    await userEvent.click(canvas.getByRole("button", { name: "Change view" }));
    const { animated } = await watching;
    await expect(animated).toBe(false);
    const slides = [...canvasElement.querySelectorAll(".page-slide")];
    await expect(slides).toHaveLength(1);
    await expect(slides[0]).not.toBe(before);
    await expect(canvas.getByRole("button", { name: "Browser" })).toBeVisible();
  },
};

export const ANewTemplateNeverMoves: Story = {
  tags: ["!dev", "!autodocs"],
  // Rust says `next`, but the view is of another template: it never slides.
  args: { change: "next", generation: 1 },
  render: (args) => <Changing {...args} nextGeneration={2} />,
  play: async ({ canvas, canvasElement, userEvent }) => {
    const watching = watch(canvasElement, 400);
    await userEvent.click(canvas.getByRole("button", { name: "Change view" }));
    await expect(await watching).toEqual({ mostSlides: 1, animated: false });
    await expect(canvas.getByRole("button", { name: "Browser" })).toBeVisible();
    await expect(canvas.queryByRole("button", { name: "Volume up" })).toBeNull();
  },
};

export const TheLeavingPageIsInert: Story = {
  tags: ["!dev", "!autodocs"],
  // While the change runs, the page leaving is still on screen, but nothing on it can be pressed.
  args: { change: "next" },
  render: (args) => <Changing {...args} />,
  play: async ({ canvas, canvasElement, userEvent }) => {
    await userEvent.click(canvas.getByRole("button", { name: "Change view" }));
    await waitFor(() => expect(canvasElement.querySelectorAll(".page-slide")).toHaveLength(2));
    const leaving = slideWith(canvasElement, "Volume up");
    await expect(leaving).toHaveAttribute("inert");
    await expect(slideWith(canvasElement, "Browser")).not.toHaveAttribute("inert");
    // A tap on its button: what the browser finds at the button's centre gets
    // the click. (`click()` on the button itself would still reach it: `inert`
    // keeps the pointer out, not a script.)
    const r = partOf(leaving, "button").getBoundingClientRect();
    const hit = document.elementFromPoint(r.left + r.width / 2, r.top + r.height / 2);
    await expect(leaving.contains(hit)).toBe(false);
    if (hit instanceof HTMLElement) hit.click();
    await expect(mocked(invoke).mock.calls.filter(([cmd]) => cmd === "press")).toEqual([]);
    await settled(canvasElement);
    await expect(partOf(canvasElement, ".page-slide")).not.toHaveAttribute("inert");
  },
};

/** A 4×4 PNG drawn in the story's own browser, as the backend would send it. */
function drawnPng(): string {
  const canvas = document.createElement("canvas");
  canvas.width = 4;
  canvas.height = 4;
  const context = canvas.getContext("2d");
  if (!context) throw new Error("no 2d context");
  context.fillStyle = "#c0392b";
  context.fillRect(0, 0, 4, 4);
  return canvas.toDataURL("image/png");
}

export const ButtonImage: Story = {
  name: "Button image",
  args: { page: pageOf([withImage(volumeUp, "t1i0")]) },
  beforeEach: () => {
    usePanelStore.setState({ images: { t1i0: drawnPng() } });
  },
  play: async ({ canvas, canvasElement }) => {
    // The image does not take the button's name: it keeps its label.
    const button = canvas.getByRole("button", { name: "Volume up" });
    const image = button.querySelector<HTMLImageElement>("img");
    if (!image) throw new Error("no img in the button");
    await expect(image.alt).toBe("");
    await waitFor(() => expect(image.naturalWidth).toBe(4));
    await expect(getComputedStyle(image).objectFit).toBe("cover");
    // It fills the face of the button, inside its 1px border.
    const face = button.getBoundingClientRect();
    const box = image.getBoundingClientRect();
    await expect(box.left - face.left).toBeCloseTo(1, 1);
    await expect(face.right - box.right).toBeCloseTo(1, 1);
    await expect(box.top - face.top).toBeCloseTo(1, 1);
    await expect(face.bottom - box.bottom).toBeCloseTo(1, 1);
    // An id the table does not have paints nothing.
    usePanelStore.setState({ images: {} });
    await waitFor(() => expect(canvasElement.querySelector("img")).toBeNull());
  },
};

/** The first element of `selector` inside `parent`. */
function partOf<T extends HTMLElement>(parent: HTMLElement, selector: string): T {
  const el = parent.querySelector<T>(selector);
  if (!el) throw new Error(`no ${selector}`);
  return el;
}

const centreY = (r: DOMRect) => r.top + r.height / 2;
const centreX = (r: DOMRect) => r.left + r.width / 2;

export const IconAndLabel: Story = {
  name: "Icon and label",
  args: { page: pageOf([withIcon(volumeUp, "t1i0")]) },
  beforeEach: () => {
    usePanelStore.setState({ images: { t1i0: drawnPng() } });
  },
  play: async ({ canvas }) => {
    const button = canvas.getByRole("button", { name: "Volume up" });
    const icon = partOf<HTMLImageElement>(button, "img.plinth-button__icon");
    await expect(icon.alt).toBe("");
    await waitFor(() => expect(icon.naturalWidth).toBe(4));
    const label = partOf(button, ".plinth-button__label");
    await expect(label).toBeVisible();
    // On a page key the icon is above the label, both centred and inside the
    // button, the icon at 45 % of the key's 80px.
    const [face, iconBox, text] = [button, icon, label].map((el) => el.getBoundingClientRect());
    await expect(iconBox.width).toBeCloseTo(36, 0);
    await expect(iconBox.height).toBeCloseTo(36, 0);
    await expect(iconBox.bottom).toBeLessThanOrEqual(text.top);
    await expect(centreX(iconBox)).toBeCloseTo(centreX(face), 0);
    await expect(centreX(text)).toBeCloseTo(centreX(face), 0);
    await expect(iconBox.top).toBeGreaterThanOrEqual(face.top);
    await expect(text.bottom).toBeLessThanOrEqual(face.bottom);
    await expect(text.left).toBeGreaterThanOrEqual(face.left);
    await expect(text.right).toBeLessThanOrEqual(face.right);
  },
};

/** A key with a tap, `Save`, and a key with no tap that shows a reading, `42%`, each with its sublabel. */
const save = { ...component("save", "Save"), sublabel: "Ctrl+S" } satisfies ComponentDto;
const cpuLoad = { ...component("cpu", "42%"), actionKind: "none", enabled: false, sublabel: "CPU" } satisfies ComponentDto;

/** The label of `key` and its sublabel, with their boxes. */
function linesOf(key: HTMLElement) {
  const label = partOf(key, ".plinth-button__label");
  const sublabel = partOf(key, ".plinth-button__sublabel");
  return { label, sublabel, labelBox: label.getBoundingClientRect(), sublabelBox: sublabel.getBoundingClientRect() };
}

export const Sublabel: Story = {
  name: "Sublabel",
  // The same two keys again with `hide_label`, beside them, and the mouse button, on.
  args: {
    page: pageOf(
      inRow([
        save,
        cpuLoad,
        hidingLabel({ ...save, id: "load", label: "Load", sublabel: "Ctrl+O" }),
        hidingLabel({ ...cpuLoad, id: "ram", label: "7%", sublabel: "RAM" }),
        { ...pageMouse, sublabel: "Kept off" },
      ]),
      1,
      5,
    ),
    mouseGuard: true,
  },
  play: async ({ canvas }) => {
    const button = canvas.getByRole("button", { name: "Save" });
    const readout = canvas.getByRole("img", { name: "42%" });
    for (const [key, description] of [
      [button, "Ctrl+S"],
      [readout, "CPU"],
    ] as const) {
      const { label, sublabel, labelBox, sublabelBox } = linesOf(key);
      const face = key.getBoundingClientRect();
      await expect(sublabel.textContent).toBe(description);
      await expect(sublabel).toBeVisible();
      // Under the label, inside the key, and smaller: `font.sublabel.size`, 12px.
      await expect(sublabelBox.top).toBeGreaterThanOrEqual(labelBox.bottom - 0.5);
      await expect(sublabelBox.bottom).toBeLessThanOrEqual(face.bottom);
      await expect(centreX(sublabelBox)).toBeCloseTo(centreX(labelBox), 0);
      await expect(getComputedStyle(sublabel).fontSize).toBe("12px");
      await expect(getComputedStyle(label).fontSize).toBe("16px");
      // Its description, never part of its name.
      await expect(key).toHaveAttribute("aria-description", description);
      await expect(key).toHaveAccessibleDescription(description);
      await expect(sublabel).toHaveAttribute("aria-hidden", "true");
    }
    // `color.button.secondary.text.rest`, #a9b0c3 in `default`, and `.toggled`, #15161e, on a
    // toggle that is on.
    await expect(getComputedStyle(linesOf(button).sublabel).color).toBe("rgb(169, 176, 195)");
    const mouse = canvas.getByRole("button", { name: "Mouse" });
    await expect(mouse).toHaveAttribute("aria-pressed", "true");
    await expect(getComputedStyle(linesOf(mouse).sublabel).color).toBe("rgb(21, 22, 30)");
    // With `hide_label`, neither line is seen; the name and the description stay.
    for (const [key, description] of [
      [canvas.getByRole("button", { name: "Load" }), "Ctrl+O"],
      [canvas.getByRole("img", { name: "7%" }), "RAM"],
    ] as const) {
      await expect(key.querySelector(".plinth-button__label")).toBeNull();
      await expect(key.querySelector(".plinth-button__sublabel")).toBeNull();
      await expect(key.textContent).not.toContain(description);
      await expect(getComputedStyle(partOf(key, ".plinth-visually-hidden")).clip).toBe("rect(0px, 0px, 0px, 0px)");
      await expect(key).toHaveAccessibleDescription(description);
    }
  },
};

export const IconOnly: Story = {
  tags: ["!dev", "!autodocs"],
  args: { page: pageOf([hidingLabel(withIcon(volumeUp, "t1i0"))]) },
  beforeEach: () => {
    usePanelStore.setState({ images: { t1i0: drawnPng() } });
  },
  play: async ({ canvas }) => {
    // The label is no longer seen, but it is still the button's name.
    const button = canvas.getByRole("button", { name: "Volume up" });
    const hidden = partOf(button, ".plinth-visually-hidden");
    await expect(hidden.textContent).toBe("Volume up");
    await expect(getComputedStyle(hidden).clip).toBe("rect(0px, 0px, 0px, 0px)");
    await expect(button.querySelector(".plinth-button__label")).toBeNull();
    // The icon alone, in the middle of the button.
    const icon = partOf<HTMLImageElement>(button, "img.plinth-button__icon");
    await waitFor(() => expect(icon.naturalWidth).toBe(4));
    const [face, box] = [button, icon].map((el) => el.getBoundingClientRect());
    await expect(centreX(box)).toBeCloseTo(centreX(face), 0);
    await expect(centreY(box)).toBeCloseTo(centreY(face), 0);
  },
};

/**
 * An icon Plinth brings, as Rust sends a named one (`lucide:<name>`): an SVG stroked in
 * `currentColor`, inlined as base64. Here a cross.
 */
const NAMED_ICON = `data:image/svg+xml;base64,${btoa(
  '<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><path d="M4 4 20 20M20 4 4 20"/></svg>',
)}`;

export const NamedIconTakesTheTextColour: Story = {
  tags: ["!dev", "!autodocs"],
  // A named icon on a button whose own `style` makes its text red (on black,
  // so the label still reads), with the icon colour Rust gives it from that
  // text, the same icon on a key with no tap, and an icon from a file beside
  // them.
  args: {
    page: pageOf(
      inRow([
        {
          ...withIcon(volumeUp, "t1i0"),
          iconMask: true,
          style: {
            "--plinth-color-button-text-rest": "#ff0000",
            "--plinth-color-button-icon-rest": "#ff0000",
            "--plinth-color-button-background-rest": "#000000",
          },
        },
        withIcon(browser, "t1i1"),
        { ...withIcon({ ...browser, id: "clock", label: "Clock", actionKind: "none", enabled: false }, "t1i0"), iconMask: true },
      ]),
      1,
      3,
    ),
  },
  beforeEach: () => {
    usePanelStore.setState({ images: { t1i0: NAMED_ICON, t1i1: drawnPng() } });
  },
  play: async ({ canvas }) => {
    const button = canvas.getByRole("button", { name: "Volume up" });
    // A mask of the icon's URI, painted in the button's text colour: red.
    const mask = partOf(button, ".plinth-button__icon > .plinth-button__icon--mask");
    await expect(mask.tagName).toBe("SPAN");
    await expect(mask).toHaveClass("plinth-button__icon--mask");
    await expect(button.querySelector("img")).toBeNull();
    const painted = getComputedStyle(mask);
    await expect(painted.maskImage).toBe(`url("${NAMED_ICON}")`);
    await expect(getComputedStyle(button).color).toBe("rgb(255, 0, 0)");
    await expect(painted.backgroundColor).toBe("rgb(255, 0, 0)");
    // An icon from a file is still an image, in a box of the same size.
    const file = partOf<HTMLImageElement>(canvas.getByRole("button", { name: "Browser" }), "img.plinth-button__icon");
    await waitFor(() => expect(file.naturalWidth).toBe(4));
    const [maskBox, fileBox] = [mask, file].map((el) => el.getBoundingClientRect());
    await expect(maskBox.width).toBeCloseTo(36, 0);
    await expect(maskBox.width).toBeCloseTo(fileBox.width, 1);
    await expect(maskBox.height).toBeCloseTo(fileBox.height, 1);
    // A key with no tap draws it the same way, in its own text colour.
    const readout = canvas.getByRole("img", { name: "Clock" });
    const readoutMask = partOf(readout, ".plinth-button__icon--mask");
    await expect(getComputedStyle(readoutMask).maskImage).toBe(`url("${NAMED_ICON}")`);
    await expect(getComputedStyle(readoutMask).backgroundColor).toBe(getComputedStyle(readout).color);
    await expect(getComputedStyle(readout).color).not.toBe("rgb(255, 0, 0)");
  },
};

export const ImageWithLabel: Story = {
  tags: ["!dev", "!autodocs"],
  args: { page: pageOf([withImage(volumeUp, "t1i0")]) },
  beforeEach: () => {
    usePanelStore.setState({ images: { t1i0: drawnPng() } });
  },
  play: async ({ canvas }) => {
    const button = canvas.getByRole("button", { name: "Volume up" });
    const image = partOf<HTMLImageElement>(button, "img.plinth-button__image");
    await waitFor(() => expect(image.naturalWidth).toBe(4));
    // The label reads on a strip at the bottom of the face, over the image.
    const label = partOf(button, ".plinth-button__label");
    const [face, strip] = [image, label].map((el) => el.getBoundingClientRect());
    await expect(strip.left).toBeCloseTo(face.left, 1);
    await expect(strip.right).toBeCloseTo(face.right, 1);
    await expect(strip.bottom).toBeCloseTo(face.bottom, 1);
    await expect(strip.height).toBeLessThan(face.height);
    const top = document.elementFromPoint(centreX(strip), centreY(strip));
    await expect(top === label || label.contains(top)).toBe(true);
    await expect(getComputedStyle(label).backgroundColor).not.toBe("rgba(0, 0, 0, 0)");
  },
};

export const IconOverImage: Story = {
  tags: ["!dev", "!autodocs"],
  // A button with an image, a named icon and a label: the image fills the
  // face, and the icon and the label are drawn over it as on a button with an
  // icon, with no strip. Beside it, a key with no tap drawn the same way.
  args: {
    page: pageOf(
      inRow([
        { ...withIcon(withImage(volumeUp, "t1i0"), "t1i1"), iconMask: true },
        { ...withIcon(withImage({ ...browser, id: "clock", label: "Clock", actionKind: "none" }, "t1i0"), "t1i1"), iconMask: true },
      ]),
      1,
      2,
    ),
  },
  beforeEach: () => {
    usePanelStore.setState({ images: { t1i0: drawnPng(), t1i1: NAMED_ICON } });
  },
  play: async ({ canvas }) => {
    const button = canvas.getByRole("button", { name: "Volume up" });
    await expect(button.querySelector(".plinth-button__image")).not.toBeNull();
    await expect(button.querySelector(".plinth-button__icon")).not.toBeNull();
    await expect(button).toHaveClass("plinth-button--image", "plinth-button--icon");
    const image = partOf<HTMLImageElement>(button, "img.plinth-button__image");
    await waitFor(() => expect(image.naturalWidth).toBe(4));
    const icon = partOf(button, ".plinth-button__icon");
    const label = partOf(button, ".plinth-button__label");
    // At the centre of the icon the icon is on top, not the image, and at
    // the centre of the label the label. The image and the icon let the
    // pointer through, which hit testing skips, so they take it for the
    // probe only.
    const [iconBox, labelBox] = [icon, label].map((el) => el.getBoundingClientRect());
    for (const el of [image, icon]) el.style.pointerEvents = "auto";
    const overIcon = document.elementFromPoint(centreX(iconBox), centreY(iconBox));
    const overLabel = document.elementFromPoint(centreX(labelBox), centreY(labelBox));
    for (const el of [image, icon]) el.style.pointerEvents = "";
    await expect(overIcon === icon || icon.contains(overIcon)).toBe(true);
    await expect(overLabel === label || label.contains(overLabel)).toBe(true);
    // The icon above the label, and the label on no strip.
    await expect(labelBox.top).toBeGreaterThanOrEqual(iconBox.bottom);
    await expect(getComputedStyle(label).backgroundColor).toBe("rgba(0, 0, 0, 0)");
    // The key with no tap has both too.
    const readout = canvas.getByRole("img", { name: "Clock" });
    await expect(readout.querySelector(".plinth-button__image")).not.toBeNull();
    await expect(readout.querySelector(".plinth-button__icon")).not.toBeNull();
  },
};

export const PageBackground: Story = {
  name: "Page background",
  // The background Rust resolved for the page: its own, or the template's default.
  args: { page: { ...pageOf(inRow([volumeUp, browser]), 1, 2), backgroundId: "t1i0" } },
  beforeEach: () => {
    usePanelStore.setState({ images: { t1i0: drawnPng() } });
  },
  play: async ({ canvas, canvasElement }) => {
    const uri = usePanelStore.getState().images.t1i0;
    const slide = partOf(canvasElement, ".page-slide");
    const style = getComputedStyle(slide);
    await expect(style.backgroundImage).toBe(`url("${uri}")`);
    await expect(style.backgroundSize).toBe("cover");
    await expect(style.backgroundRepeat).toBe("no-repeat");
    // It covers the whole page, and the buttons stay on it, with their names.
    const [area, cover] = [partOf(canvasElement, ".page"), slide].map((el) => el.getBoundingClientRect());
    await expect(cover.width).toBeCloseTo(area.width, 1);
    await expect(cover.height).toBeCloseTo(area.height, 1);
    await expect(canvas.getByRole("button", { name: "Volume up" })).toBeVisible();
    await expect(canvas.getByRole("button", { name: "Browser" })).toBeVisible();
    // A URI that `safeImageSrc` refuses never becomes a background, even if
    // it reached the table, nor does an id the table does not have.
    usePanelStore.setState({ images: { t1i0: "data:image/bmp;base64,Qk0=" } });
    await waitFor(() => expect(getComputedStyle(slide).backgroundImage).toBe("none"));
    usePanelStore.setState({ images: { t1i0: uri } });
    await waitFor(() => expect(getComputedStyle(slide).backgroundImage).toBe(`url("${uri}")`));
    usePanelStore.setState({ images: {} });
    await waitFor(() => expect(getComputedStyle(slide).backgroundImage).toBe("none"));
  },
};

/**
 * A GIF of 4 × 4 in two frames, red then blue, played forever: an animated
 * image as Rust sends it, with its first frame by its id and `-still`.
 */
const ANIMATED_GIF =
  "data:image/gif;base64,R0lGODlhBAAEAIEAAMgoKChQyAAAAAAAACH/C05FVFNDQVBFMi4wAwEAAAAh+QQAMgAAACwAAAAABAAEAAACCgQIECBAgAABAgUAIfkEADIAAAAsAAAAAAQABAAAAgpMmDBhwoQJEyYFADs=";

export const AnAnimatedImageStandsStillWithReducedMotion: Story = {
  tags: ["!dev", "!autodocs"],
  // The same animated image on a button, as the icon of a key with no tap, and behind the page.
  args: {
    page: {
      ...pageOf(inRow([withImage(volumeUp, "t1i0"), withIcon({ ...browser, actionKind: "none" }, "t1i0")]), 1, 2),
      backgroundId: "t1i0",
    },
    motion: "reduced",
  },
  beforeEach: () => {
    usePanelStore.setState({
      view: viewWith([[volumeUp]], { motion: "reduced" }),
      images: { t1i0: ANIMATED_GIF, "t1i0-still": drawnPng() },
    });
  },
  play: async ({ canvas, canvasElement }) => {
    const still = usePanelStore.getState().images["t1i0-still"];
    const image = partOf<HTMLImageElement>(canvas.getByRole("button", { name: "Volume up" }), "img.plinth-button__image");
    const icon = partOf<HTMLImageElement>(canvas.getByRole("img", { name: "Browser" }), "img.plinth-button__icon");
    // With `Reduce motion`, each shows the first frame.
    await expect(image.getAttribute("src")).toBe(still);
    await expect(icon.getAttribute("src")).toBe(still);
    await expect(getComputedStyle(partOf(canvasElement, ".page-slide")).backgroundImage).toBe(`url("${still}")`);
    // When the panel moves again, the keys show the animation.
    const view = usePanelStore.getState().view;
    if (view === null) throw new Error("no view");
    usePanelStore.setState({ view: { ...view, motion: "always" } });
    await waitFor(() => expect(image.getAttribute("src")).toBe(ANIMATED_GIF));
    await expect(icon.getAttribute("src")).toBe(ANIMATED_GIF);
  },
};

export const AnAnimatedBackgroundMovesWithMotion: Story = {
  tags: ["!dev", "!autodocs"],
  args: { page: { ...pageOf([volumeUp]), backgroundId: "t1i0" }, motion: "always" },
  beforeEach: () => {
    usePanelStore.setState({ images: { t1i0: ANIMATED_GIF, "t1i0-still": drawnPng() } });
  },
  play: async ({ canvasElement }) => {
    await expect(getComputedStyle(partOf(canvasElement, ".page-slide")).backgroundImage).toBe(`url("${ANIMATED_GIF}")`);
  },
};

/** `color.button.*` of the button's own `style`, as Rust writes them. */
const OWN_STYLE: ThemeVars = {
  "--plinth-color-button-background-rest": "#7a1f2b",
  "--plinth-color-button-text-rest": "#ffffff",
  "--plinth-color-button-border": "#f2c14e",
  "--plinth-color-button-background-pressed": "#9b2c3a",
};

/** A name no token has, which no type lets a story write: as if it came from outside. */
const UNTYPED_NAME: Record<string, string> = { "--evil": "#000000" };

export const StyledButton: Story = {
  name: "Styled button",
  args: {
    page: pageOf(
      [
        // A name outside `--plinth-` never reaches the button, as in the theme.
        { ...volumeUp, style: { ...OWN_STYLE, ...UNTYPED_NAME } },
        component("browser", "Browser", { row: 0, col: 1 }),
      ],
      1,
      2,
    ),
  },
  play: async ({ canvas }) => {
    const styled = getComputedStyle(canvas.getByRole("button", { name: "Volume up" }));
    await expect(styled.getPropertyValue("--evil")).toBe("");
    await expect(styled.backgroundColor).toBe("rgb(122, 31, 43)");
    await expect(styled.color).toBe("rgb(255, 255, 255)");
    await expect(styled.borderTopColor).toBe("rgb(242, 193, 78)");
    await expect(styled.getPropertyValue("--plinth-color-button-background-pressed")).toBe("#9b2c3a");
    // The rest of the look is the theme's: its border width and radius.
    await expect(styled.borderTopWidth).toBe("1px");
    await expect(styled.borderTopLeftRadius).toBe("10px");
    // Its neighbour keeps the theme's colours (themes/default.json).
    const plain = getComputedStyle(canvas.getByRole("button", { name: "Browser" }));
    await expect(plain.backgroundColor).toBe("rgb(38, 42, 59)");
    await expect(plain.color).toBe("rgb(230, 232, 240)");
    await expect(plain.borderTopColor).toBe("rgb(98, 106, 144)");
  },
};

export const AnUnavailableKeyIsDimmedAndStillPresses: Story = {
  tags: ["!dev", "!autodocs"],
  args: {
    page: pageOf(inRow([volumeUp, { ...component("browser", "Browser"), enabled: false }]), 1, 2),
  },
  play: async ({ canvas, canvasElement, userEvent }) => {
    await settled(canvasElement);
    const available = canvas.getByRole("button", { name: "Volume up" });
    const unavailable = canvas.getByRole("button", { name: "Browser" });
    // The key a press would not move is dimmed, and says so…
    await expect(unavailable).toHaveAttribute("aria-disabled", "true");
    await expect(getComputedStyle(unavailable).opacity).toBe("0.45");
    // …its neighbour is not…
    await expect(available).not.toHaveAttribute("aria-disabled");
    await expect(getComputedStyle(available).opacity).toBe("1");
    // …and it still presses: Rust, not the UI, decides what a press does.
    await expect(unavailable).not.toHaveAttribute("disabled");
    await userEvent.click(unavailable);
    await expect(invoke).toHaveBeenCalledWith("press", { componentId: "browser", viewKey: "root/p0" });
  },
};

export const AKeyWithNoTapIsAnImageOfItsValue: Story = {
  tags: ["!dev", "!autodocs"],
  args: {
    page: pageOf(
      inRow([{ ...component("clock", "13:05"), actionKind: "none", enabled: false }, component("browser", "Browser")]),
      1,
      2,
    ),
  },
  play: async ({ canvas, canvasElement }) => {
    await settled(canvasElement);
    // Read as an image of its value, not a button…
    const clock = canvas.getByRole("img", { name: "13:05" });
    await expect(canvas.queryByRole("button", { name: "13:05" })).toBeNull();
    await expect(clock).toHaveTextContent("13:05");
    // …drawn as a key, never dimmed, and the pointer goes through it to the page.
    await expect(clock).toHaveClass("plinth-button");
    await expect(clock).not.toHaveAttribute("aria-disabled");
    await expect(getComputedStyle(clock).opacity).toBe("1");
    await expect(getComputedStyle(clock).pointerEvents).toBe("none");
    await expect(canvas.getByRole("button", { name: "Browser" })).toBeVisible();
  },
};

// --- The long press ---

const held = withLongPress(component("held", "Held"));

/**
 * The whole panel, as `Panel` draws it from the store's view: its `.panel`
 * carries the template's `effects.longPress`, `long_press_ms` and the
 * user's `motion`, as in the app.
 */
function longPressStory({
  button = held,
  longPress = "fill",
  longPressMs = 500,
  motion = "always",
}: {
  button?: ComponentDto;
  longPress?: Effects["longPress"];
  longPressMs?: number;
  motion?: MotionMode;
} = {}) {
  const view = viewWith([[button]], {
    effects: { pageTransition: "slide", press: "lighten", longPress, hold: "glow", loop: "pulse" },
    gestures: { longPressMs, doubleTapMs: 300 },
    motion,
  });
  return {
    render: () => <Panel />,
    beforeEach: () => {
      usePanelStore.setState({ view });
      mocked(invoke).mockResolvedValue(view);
    },
  } satisfies Story;
}

/** The layer a long press draws on `button`. */
function longPressLayer(button: HTMLElement): HTMLElement {
  const layer = button.querySelector<HTMLElement>(".plinth-button__long-press");
  if (!layer) throw new Error("no long-press layer");
  return layer;
}

/** The long press's `press`, once it has gone out. */
const LONG_PRESS = { componentId: "held", viewKey: "root/p0", gesture: "longPress" };

export const LongPressFill: Story = {
  tags: ["!dev", "!autodocs"],
  ...longPressStory({ longPressMs: 800 }),
  play: async ({ canvas, userEvent }) => {
    const button = canvas.getByRole("button", { name: "Held" });
    const layer = longPressLayer(button);
    const firedAt: number[] = [];
    // Whether the flash was already on the button when the press went out.
    const flashingAtPress: boolean[] = [];
    const answer = usePanelStore.getState().view;
    mocked(invoke).mockImplementation(async () => {
      firedAt.push(performance.now());
      flashingAtPress.push(
        button.hasAttribute("data-fired") && getComputedStyle(layer).animationName === "plinth-long-press-flash",
      );
      return answer;
    });
    const downAt = performance.now();
    await userEvent.pointer({ keys: "[MouseLeft>]", target: button });
    // Held: the layer rises over the template's 800 ms of `long_press_ms`…
    await expect(button).toHaveAttribute("data-holding");
    const rising = getComputedStyle(layer);
    await expect(rising.animationName).toBe("plinth-long-press-fill");
    await expect(rising.animationDuration).toBe("0.8s");
    // …in `color.button.background.toggled` #e0b05c at 40 %, not the
    // `background.pressed` #343a55 that `lighten` gives the held button, so
    // it shows over it.
    await expect(rising.backgroundColor).toBe("color(srgb 0.878431 0.690196 0.360784 / 0.4)");
    await expect(rising.backgroundColor).not.toBe("rgb(52, 58, 85)");
    // At 800 ms, not before, the long press fires, with a flash, and nothing more.
    await waitFor(() => expect(button).toHaveAttribute("data-fired"), { timeout: 2000 });
    await expect(getComputedStyle(layer).animationName).toBe("plinth-long-press-flash");
    await expect(button).not.toHaveAttribute("data-holding");
    await expect(invoke).toHaveBeenCalledWith("press", LONG_PRESS);
    await expect(firedAt[0] - downAt).toBeGreaterThanOrEqual(800);
    // The flash shows when the key goes out, not a render later.
    await expect(flashingAtPress).toEqual([true]);
    await userEvent.pointer({ keys: "[/MouseLeft]", target: button });
    await expect(invoke).toHaveBeenCalledTimes(1);
    await waitFor(() => expect(button).not.toHaveAttribute("data-fired"));
  },
};

export const LongPressPulse: Story = {
  tags: ["!dev", "!autodocs"],
  ...longPressStory({ longPress: "pulse" }),
  play: async ({ canvas, userEvent }) => {
    const button = canvas.getByRole("button", { name: "Held" });
    const layer = longPressLayer(button);
    await userEvent.pointer({ keys: "[MouseLeft>]", target: button });
    // With `pulse` no layer rises while it is held…
    await expect(button).toHaveAttribute("data-holding");
    await expect(getComputedStyle(layer).animationName).toBe("none");
    // …and it flashes when it fires.
    await waitFor(() => expect(button).toHaveAttribute("data-fired"));
    await expect(getComputedStyle(layer).animationName).toBe("plinth-long-press-flash");
    await expect(invoke).toHaveBeenCalledWith("press", LONG_PRESS);
    await userEvent.pointer({ keys: "[/MouseLeft]", target: button });
  },
};

export const LongPressNone: Story = {
  tags: ["!dev", "!autodocs"],
  ...longPressStory({ longPress: "none" }),
  play: async ({ canvas, userEvent }) => {
    const button = canvas.getByRole("button", { name: "Held" });
    const layer = longPressLayer(button);
    // The layer stays flat and still: nothing while it is held…
    const flat = "matrix(1, 0, 0, 0, 0, 0)";
    await userEvent.pointer({ keys: "[MouseLeft>]", target: button });
    await expect(button).toHaveAttribute("data-holding");
    await expect(getComputedStyle(layer).animationName).toBe("none");
    await expect(getComputedStyle(layer).transform).toBe(flat);
    // …nor when it fires, and the long press still goes out.
    await waitFor(() => expect(button).toHaveAttribute("data-fired"));
    await expect(getComputedStyle(layer).animationName).toBe("none");
    await expect(getComputedStyle(layer).transform).toBe(flat);
    await expect(invoke).toHaveBeenCalledWith("press", LONG_PRESS);
    await userEvent.pointer({ keys: "[/MouseLeft]", target: button });
  },
};

export const LongPressReduced: Story = {
  tags: ["!dev", "!autodocs"],
  ...longPressStory({ motion: "reduced" }),
  play: async ({ canvas, userEvent }) => {
    const button = canvas.getByRole("button", { name: "Held" });
    const layer = longPressLayer(button);
    await userEvent.pointer({ keys: "[MouseLeft>]", target: button });
    // With `Reduce motion` no layer rises while it is held…
    await expect(button).toHaveAttribute("data-holding");
    await expect(getComputedStyle(layer).animationName).toBe("none");
    // …and it only flashes when it fires.
    await waitFor(() => expect(button).toHaveAttribute("data-fired"));
    await expect(getComputedStyle(layer).animationName).toBe("plinth-long-press-flash");
    await expect(invoke).toHaveBeenCalledWith("press", LONG_PRESS);
    await userEvent.pointer({ keys: "[/MouseLeft]", target: button });
  },
};

export const ADisabledLongPressDrawsNothing: Story = {
  tags: ["!dev", "!autodocs"],
  ...longPressStory({ button: withLongPress(component("held", "Held"), false) }),
  play: async ({ canvas, userEvent }) => {
    const button = canvas.getByRole("button", { name: "Held" });
    // Rust says the long press would not go through now: no layer, no state…
    await expect(button.querySelector(".plinth-button__long-press")).toBeNull();
    await userEvent.pointer({ keys: "[MouseLeft>]", target: button });
    await expect(button).not.toHaveAttribute("data-holding");
    // …and it still fires, for Rust to refuse.
    await waitFor(() => expect(invoke).toHaveBeenCalledWith("press", LONG_PRESS));
    await userEvent.pointer({ keys: "[/MouseLeft]", target: button });
  },
};

// --- A held key ---

/**
 * The whole panel with `Autorun`, a button whose key Rust says is held, and
 * `Walk`, one that holds nothing now, under the template's `effects.hold`.
 */
function holdStory(hold: Effects["hold"]) {
  const view = viewWith(
    [
      inRow([holdComponent("autorun", "Autorun", true), holdComponent("walk", "Walk", false)]),
    ],
    { effects: { pageTransition: "slide", press: "lighten", longPress: "fill", hold, loop: "pulse" } },
  );
  return {
    render: () => <Panel />,
    beforeEach: () => {
      usePanelStore.setState({ view });
      mocked(invoke).mockResolvedValue(view);
    },
  } satisfies Story;
}

/** `color.button.background.toggled` #e0b05c and `color.button.border` #626a90 of the default theme. */
const TOGGLED = "rgb(224, 176, 92)";
const BORDER = "rgb(98, 106, 144)";

export const HoldGlow: Story = {
  tags: ["!dev", "!autodocs"],
  ...holdStory("glow"),
  play: async ({ canvas }) => {
    const held = canvas.getByRole("button", { name: "Autorun" });
    const idle = canvas.getByRole("button", { name: "Walk" });
    // The held button says so, and its border takes `color.button.background.toggled`, fixed.
    await expect(held).toHaveAttribute("data-active", "hold");
    const border = getComputedStyle(held);
    for (const side of [border.borderTopColor, border.borderRightColor, border.borderBottomColor, border.borderLeftColor]) {
      await expect(side).toBe(TOGGLED);
    }
    await expect(border.borderTopStyle).toBe("solid");
    await expect(parseFloat(border.borderTopWidth)).toBeGreaterThanOrEqual(2);
    await expect(border.animationName).toBe("none");
    // The one that holds nothing keeps the theme's border.
    await expect(idle).not.toHaveAttribute("data-active");
    await expect(getComputedStyle(idle).borderTopColor).toBe(BORDER);
  },
};

export const HoldNone: Story = {
  tags: ["!dev", "!autodocs"],
  ...holdStory("none"),
  play: async ({ canvas }) => {
    const held = canvas.getByRole("button", { name: "Autorun" });
    const idle = canvas.getByRole("button", { name: "Walk" });
    // Held, as the view says, but drawn as any other button.
    await expect(held).toHaveAttribute("data-active", "hold");
    await expect(getComputedStyle(held).borderTopColor).toBe(BORDER);
    await expect(getComputedStyle(held).borderTopWidth).toBe("1px");
    await expect(getComputedStyle(held).boxShadow).toBe(getComputedStyle(idle).boxShadow);
  },
};

// --- A loop ---

/** A button whose body is a loop, in the cell `at`; `everyMs` when Rust says it runs now. */
function loopComponent(id: string, label: string, everyMs: number | null): ComponentDto {
  return {
    ...component(id, label),
    actionKind: "steps",
    ...(everyMs !== null && { active: { kind: "loop" as const, everyMs } }),
  };
}

/**
 * The whole panel with `Fast`, a loop Rust says runs a round every 100 ms,
 * `Slow`, one every 2 s, and `Idle`, one that does not run now, under the
 * template's `effects.loop` and the user's `motion`.
 */
function loopStory(loop: Effects["loop"], motion: MotionMode = "always") {
  const view = viewWith(
    [inRow([loopComponent("fast", "Fast", 100), loopComponent("slow", "Slow", 2000), loopComponent("idle", "Idle", null)])],
    { effects: { pageTransition: "slide", press: "lighten", longPress: "fill", hold: "glow", loop }, motion },
  );
  return {
    render: () => <Panel />,
    beforeEach: () => {
      usePanelStore.setState({ view });
      mocked(invoke).mockResolvedValue(view);
    },
  } satisfies Story;
}

/** That `button` has the fixed border of `color.button.background.toggled`, at least 2px. */
async function expectToggledBorder(button: HTMLElement) {
  const style = getComputedStyle(button);
  for (const side of [style.borderTopColor, style.borderRightColor, style.borderBottomColor, style.borderLeftColor]) {
    await expect(side).toBe(TOGGLED);
  }
  await expect(style.borderTopStyle).toBe("solid");
  await expect(parseFloat(style.borderTopWidth)).toBeGreaterThanOrEqual(2);
}

export const LoopPulse: Story = {
  tags: ["!dev", "!autodocs"],
  ...loopStory("pulse"),
  play: async ({ canvas }) => {
    const fast = canvas.getByRole("button", { name: "Fast" });
    const slow = canvas.getByRole("button", { name: "Slow" });
    // A running loop says so, and beats once a round, forever…
    for (const button of [fast, slow]) {
      await expect(button).toHaveAttribute("data-active", "loop");
      await expect(button).toHaveAttribute("data-active-effect", "pulse");
      const style = getComputedStyle(button);
      await expect(style.animationName).toBe("plinth-loop-pulse");
      await expect(style.animationIterationCount).toBe("infinite");
      await expect(parseFloat(style.borderTopWidth)).toBeGreaterThanOrEqual(2);
    }
    // …every `everyMs`, but never faster than 500 ms: at most two flashes a second.
    await expect(getComputedStyle(fast).animationDuration).toBe("0.5s");
    await expect(getComputedStyle(slow).animationDuration).toBe("2s");
    // The one that does not run keeps the theme's border, still.
    const idle = canvas.getByRole("button", { name: "Idle" });
    await expect(idle).not.toHaveAttribute("data-active");
    await expect(getComputedStyle(idle).animationName).toBe("none");
    await expect(getComputedStyle(idle).borderTopColor).toBe(BORDER);
  },
};

export const LoopGlow: Story = {
  tags: ["!dev", "!autodocs"],
  ...loopStory("glow"),
  play: async ({ canvas }) => {
    const fast = canvas.getByRole("button", { name: "Fast" });
    // The glow of a held key: a fixed border, no beat.
    await expect(fast).toHaveAttribute("data-active", "loop");
    await expect(fast).toHaveAttribute("data-active-effect", "glow");
    await expectToggledBorder(fast);
    await expect(getComputedStyle(fast).animationName).toBe("none");
    await expect(getComputedStyle(canvas.getByRole("button", { name: "Idle" })).borderTopColor).toBe(BORDER);
  },
};

export const LoopNone: Story = {
  tags: ["!dev", "!autodocs"],
  ...loopStory("none"),
  play: async ({ canvas }) => {
    const fast = canvas.getByRole("button", { name: "Fast" });
    // Running, as the view says, but drawn as any other button.
    await expect(fast).toHaveAttribute("data-active", "loop");
    await expect(getComputedStyle(fast).borderTopColor).toBe(BORDER);
    await expect(getComputedStyle(fast).animationName).toBe("none");
  },
};

/**
 * The rules of panel.css inside `@media (prefers-reduced-motion: reduce)`
 * that apply to `el` as it is now: what the system's Reduce motion adds.
 */
function reducedMotionRules(el: Element): CSSStyleRule[] {
  const rules: CSSStyleRule[] = [];
  for (const sheet of Array.from(document.styleSheets)) {
    for (const rule of Array.from(sheet.cssRules)) {
      if (!(rule instanceof CSSMediaRule) || !rule.media.mediaText.includes("prefers-reduced-motion: reduce")) continue;
      for (const inner of Array.from(rule.cssRules)) {
        if (inner instanceof CSSStyleRule && el.matches(inner.selectorText)) rules.push(inner);
      }
    }
  }
  return rules;
}

export const LoopReduced: Story = {
  tags: ["!dev", "!autodocs"],
  ...loopStory("pulse", "reduced"),
  play: async ({ canvas }) => {
    const fast = canvas.getByRole("button", { name: "Fast" });
    // With the user's `Reduce motion` the pulse does not beat: a fixed border.
    await expect(fast).toHaveAttribute("data-active-effect", "pulse");
    await expect(getComputedStyle(fast).animationName).toBe("none");
    await expectToggledBorder(fast);

    // Following the system (`system`), it beats while the system asks for motion…
    const view = usePanelStore.getState().view;
    if (view === null) throw new Error("no view");
    usePanelStore.setState({ view: { ...view, motion: "system" } });
    await waitFor(() => expect(getComputedStyle(fast).animationName).toBe("plinth-loop-pulse"));
    // …and when it asks for less, a rule of its own stops the beat on that very button.
    const stopping = reducedMotionRules(fast).filter((rule) => rule.style.animationName === "none");
    await expect(stopping.length).toBeGreaterThan(0);
    // The one that does not run has nothing to stop.
    await expect(reducedMotionRules(canvas.getByRole("button", { name: "Idle" })).filter((r) => r.selectorText.includes("loop"))).toEqual([]);
  },
};

/** `Small` keys, 64px, with `Fill screen`: the page's grid stretched over its area. */
const FILL_GRID = { cols: 10, rows: 3, keySize: 64, mode: "fill" } as const;

/** The page in a frame of `width` × `height`, as the panel window would hold it. */
function framed(width: number, height: number) {
  return function Framed(args: ComponentProps<typeof PageView>) {
    return (
      <div style={{ display: "flex", width, height }}>
        <PageView {...args} />
      </div>
    );
  };
}

export const FillWithScalingContent: Story = {
  tags: ["!dev", "!autodocs"],
  // A tall button: one cell of a 2×2 page, in a frame taller than wide.
  args: {
    page: pageOf(
      [
        withIcon(volumeUp, "t1i0"),
        component("browser", "Browser", { row: 0, col: 1 }),
        component("map", "Map", { row: 1, col: 0 }),
        component("quest", "Quest", { row: 1, col: 1 }),
      ],
      2,
      2,
    ),
    grid: FILL_GRID,
  },
  beforeEach: () => {
    usePanelStore.setState({ images: { t1i0: drawnPng() } });
  },
  render: framed(300, 480),
  play: async ({ canvas }) => {
    const button = canvas.getByRole("button", { name: "Volume up" });
    const icon = partOf<HTMLImageElement>(button, "img.plinth-button__icon");
    await waitFor(() => expect(icon.naturalWidth).toBe(4));
    const label = partOf(button, ".plinth-button__label");
    const [face, iconBox, text] = [button, icon, label].map((el) => el.getBoundingClientRect());
    // The button is taller than wide, and fills its cell of the stretched grid.
    await expect(face.height).toBeGreaterThan(face.width);
    await expect(face.width).toBeGreaterThan(64);
    // The icon grows with it, past the 36px of a fixed `Medium` key…
    await expect(iconBox.width).toBeGreaterThan(36);
    await expect(iconBox.height).toBeCloseTo(iconBox.width, 0);
    // …above the label, both centred and inside the button.
    await expect(iconBox.bottom).toBeLessThanOrEqual(text.top);
    await expect(centreX(iconBox)).toBeCloseTo(centreX(face), 0);
    await expect(centreX(text)).toBeCloseTo(centreX(face), 0);
    await expect(iconBox.top).toBeGreaterThanOrEqual(face.top);
    await expect(text.bottom).toBeLessThanOrEqual(face.bottom);
    // The label grows too, from the 16px of `font.label.size`.
    await expect(parseFloat(getComputedStyle(label).fontSize)).toBeGreaterThan(16);
  },
};

export const SublabelFillsTheKey: Story = {
  tags: ["!dev", "!autodocs"],
  // Two large keys of a 1×2 page: a key with a tap and one with no tap.
  args: {
    page: pageOf(inRow([save, cpuLoad]), 1, 2),
    grid: FILL_GRID,
  },
  render: framed(600, 300),
  play: async ({ canvas }) => {
    for (const key of [canvas.getByRole("button", { name: "Save" }), canvas.getByRole("img", { name: "42%" })]) {
      const { label, sublabel, labelBox, sublabelBox } = linesOf(key);
      await expect(key.getBoundingClientRect().height).toBeGreaterThan(200);
      // It grows with the key, past `font.sublabel.size`, and stays smaller than the label.
      const size = parseFloat(getComputedStyle(sublabel).fontSize);
      await expect(size).toBeGreaterThan(12);
      await expect(size).toBeLessThan(parseFloat(getComputedStyle(label).fontSize));
      // Still under the label, inside the key.
      await expect(sublabelBox.top).toBeGreaterThanOrEqual(labelBox.bottom - 0.5);
      await expect(sublabelBox.bottom).toBeLessThanOrEqual(key.getBoundingClientRect().bottom);
    }
  },
};

export const WideButtonPutsTheIconBeside: Story = {
  tags: ["!dev", "!autodocs"],
  // A button of 1 row by 3 columns, much wider than tall.
  args: {
    page: pageOf([spanning(withIcon(volumeUp, "t1i0"), 1, 3)], 1, 3),
    grid: FILL_GRID,
  },
  beforeEach: () => {
    usePanelStore.setState({ images: { t1i0: drawnPng() } });
  },
  play: async ({ canvas }) => {
    const button = canvas.getByRole("button", { name: "Volume up" });
    const icon = partOf<HTMLImageElement>(button, "img.plinth-button__icon");
    await waitFor(() => expect(icon.naturalWidth).toBe(4));
    const label = partOf(button, ".plinth-button__label");
    const [face, iconBox, text] = [button, icon, label].map((el) => el.getBoundingClientRect());
    await expect(face.width).toBeGreaterThan(1.5 * face.height);
    // The icon to the left of the label, on the same line, both inside the button.
    await expect(iconBox.right).toBeLessThanOrEqual(text.left);
    await expect(centreY(iconBox)).toBeCloseTo(centreY(text), 0);
    await expect(iconBox.left).toBeGreaterThanOrEqual(face.left);
    await expect(text.right).toBeLessThanOrEqual(face.right);
    await expect(iconBox.top).toBeGreaterThanOrEqual(face.top);
    await expect(iconBox.bottom).toBeLessThanOrEqual(face.bottom);
  },
};
