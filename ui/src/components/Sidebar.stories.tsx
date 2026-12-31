import type { Meta, StoryObj } from "@storybook/react-vite";
import { invoke } from "@tauri-apps/api/core";
import { expect, mocked, waitFor } from "storybook/test";

import type { ComponentDto } from "../adapters/panelApi";
import { usePanelStore } from "../store/panelStore";
import sliceTheme from "../testing/fixtures/slice-theme.json";
import defaultTheme from "../testing/fixtures/themes/default.json";
import { PanelFrame } from "../testing/PanelFrame";
import { asToggled } from "../../e2e/fakeBackend";
import { appComponent, component, hidingLabel, viewWith, withIcon, withImage } from "../testing/views";
import { Sidebar } from "./Sidebar";

const lock = appComponent("lock", "Lock", "toggle_lock");
const switchSide = appComponent("switch_side", "Switch side", "switch_sidebar");
const quit = appComponent("quit", "Quit", "quit");
const mouse = appComponent("mouse", "Mouse", "toggle_mouse_guard", 1);
/** The root deck on its second page of three. */
const location = viewWith([[], [], []], { at: 1 }).view.location;

const meta = {
  title: "Components/Sidebar",
  component: Sidebar,
  // A docs page with the description of the component and of each prop.
  tags: ["autodocs"],
  args: { components: [lock, switchSide, quit], locked: false, mouseGuard: true, viewKey: "root/p0", location, indicator: true },
  beforeEach: () => {
    // A press needs the view it was made on.
    const view = viewWith([], { sidebar: [lock, switchSide, quit] });
    usePanelStore.setState({ ...usePanelStore.getInitialState(), view }, true);
    mocked(invoke).mockResolvedValue(view);
  },
} satisfies Meta<typeof Sidebar>;

export default meta;
type Story = StoryObj<typeof meta>;

export const Unlocked: Story = {
  name: "Unlocked",
  beforeEach: () => {
    mocked(invoke).mockResolvedValue(viewWith([], { locked: true, sidebar: [lock, switchSide, quit] }));
  },
  play: async ({ canvas, userEvent }) => {
    const button = canvas.getByRole("button", { name: "Lock" });
    await expect(button).toHaveAttribute("aria-pressed", "false");

    await userEvent.click(button);

    await expect(invoke).toHaveBeenCalledWith("press", { componentId: "lock", viewKey: "root/p0" });
    await expect(usePanelStore.getState().view?.locked).toBe(true);
  },
};

export const Locked: Story = {
  name: "Locked",
  args: { locked: true },
  play: async ({ canvas }) => {
    await expect(canvas.getByRole("button", { name: "Lock" })).toHaveAttribute("aria-pressed", "true");
    await expect(canvas.getByRole("button", { name: "Quit" })).not.toHaveAttribute("aria-pressed");
  },
};

export const InSpanish: Story = {
  name: "In Spanish",
  parameters: { language: "es" },
  args: { locked: true },
  play: async ({ canvas, canvasElement }) => {
    await expect(canvas.getByRole("complementary", { name: "Barra lateral" })).toBe(asideOf(canvasElement));
    await expect(canvas.getByRole("img", { name: "Página 2 de 3" })).toBeVisible();
    // The labels are the template's, whatever language Plinth is in.
    await expect(canvas.getAllByRole("button").map((b) => b.textContent)).toEqual(["Lock", "Switch side", "Quit"]);
  },
};

export const SwitchSidePresses: Story = {
  tags: ["!dev", "!autodocs"],
  play: async ({ canvas, userEvent }) => {
    await userEvent.click(canvas.getByRole("button", { name: "Switch side" }));
    await expect(invoke).toHaveBeenCalledWith("press", { componentId: "switch_side", viewKey: "root/p0" });
  },
};

export const MouseKeptOff: Story = {
  name: "Mouse guard",
  args: { components: [lock, mouse, quit], mouseGuard: true },
  play: async ({ canvas, userEvent }) => {
    const button = canvas.getByRole("button", { name: "Mouse" });
    await expect(button).toHaveAttribute("aria-pressed", "true");
    // Painted as toggled, not as the lock, which is off.
    await expect(getComputedStyle(button).color).not.toBe(getComputedStyle(canvas.getByRole("button", { name: "Lock" })).color);

    await userEvent.click(button);

    await expect(invoke).toHaveBeenCalledWith("press", { componentId: "mouse", viewKey: "root/p0" });
  },
};

export const MouseLetIn: Story = {
  tags: ["!dev", "!autodocs"],
  args: { components: [lock, mouse, quit], mouseGuard: false },
  play: async ({ canvas }) => {
    await expect(canvas.getByRole("button", { name: "Mouse" })).toHaveAttribute("aria-pressed", "false");
  },
};

export const QuitAsksFirst: Story = {
  tags: ["!dev", "!autodocs"],
  play: async ({ canvas, userEvent }) => {
    await userEvent.click(canvas.getByRole("button", { name: "Quit" }));
    // Nothing goes to Rust yet: the panel asks, and the press waits for the answer.
    await expect(invoke).not.toHaveBeenCalledWith("press", expect.anything());
    await expect(usePanelStore.getState().quitPrompt).toEqual({ componentId: "quit", viewKey: "root/p0", touch: false });
  },
};

export const PressFails: Story = {
  tags: ["!dev", "!autodocs"],
  beforeEach: () => {
    mocked(invoke).mockRejectedValue("unknown");
  },
  play: async ({ canvas, userEvent }) => {
    await userEvent.click(canvas.getByRole("button", { name: "Lock" }));
    await expect(usePanelStore.getState().error).toEqual({ failed: { what: "press", button: "Lock" }, reason: "unknown" });
  },
};

/** The `<aside>` the story renders. */
function asideOf(canvasElement: HTMLElement): HTMLElement {
  const el = canvasElement.querySelector<HTMLElement>(".sidebar");
  if (!el) throw new Error("no .sidebar");
  return el;
}

export const ColumnWidth: Story = {
  tags: ["!dev", "!autodocs"],
  play: async ({ canvasElement }) => {
    const aside = asideOf(canvasElement);
    // `size.sidebar.width` 128px and `color.sidebar.background` #191b26 in themes/default.json.
    await expect(aside.getBoundingClientRect().width).toBe(128);
    await expect(getComputedStyle(aside).backgroundColor).toBe("rgb(25, 27, 38)");
    // Behind it, the panel takes `color.panel.background` #11121a.
    const panel = aside.closest<HTMLElement>(".panel");
    await expect(panel && getComputedStyle(panel).backgroundColor).toBe("rgb(17, 18, 26)");
  },
};

export const TheIndicatorSitsAboveTheButtons: Story = {
  tags: ["!dev", "!autodocs"],
  play: async ({ canvas, canvasElement }) => {
    const aside = asideOf(canvasElement);
    const strip = aside.firstElementChild;
    if (!(strip instanceof HTMLElement)) throw new Error("the sidebar is empty");
    await expect(strip).toHaveClass("sidebar-indicator");
    await expect(canvas.getByRole("img", { name: "Page 2 of 3" })).toBe(strip);
    // Below the sidebar's padding (8px) comes the strip,
    // `size.sidebar-indicator.height` 24px, then `size.sidebar.gap` (8px), then
    // the first button.
    const top = strip.getBoundingClientRect().top;
    await expect(top).toBeCloseTo(aside.getBoundingClientRect().top + 8, 1);
    const first = canvas.getByRole("button", { name: "Lock" }).getBoundingClientRect();
    await expect(first.top).toBeCloseTo(top + 24 + 8, 1);
  },
};

export const NoIndicatorStrip: Story = {
  tags: ["!dev", "!autodocs"],
  // A template of one page and no folder: the strip would show nothing.
  args: { indicator: false },
  play: async ({ canvas, canvasElement }) => {
    const aside = asideOf(canvasElement);
    await expect(aside.querySelector(".sidebar-indicator")).toBeNull();
    // The first button starts right below the sidebar's padding (8px).
    const first = canvas.getByRole("button", { name: "Lock" }).getBoundingClientRect();
    await expect(first.top).toBeCloseTo(aside.getBoundingClientRect().top + 8, 1);
  },
};

export const ButtonsShareTheHeight: Story = {
  tags: ["!dev", "!autodocs"],
  play: async ({ canvasElement }) => {
    const aside = asideOf(canvasElement).getBoundingClientRect();
    const buttons = [...canvasElement.querySelectorAll<HTMLElement>(".sidebar > button")];
    const rects = buttons.map((b) => b.getBoundingClientRect());
    await expect(rects).toHaveLength(3);
    // The column fills the panel's height: the indicator strip (24px) at the
    // top, then one column of equal buttons down to the sidebar's padding
    // (8px) at the bottom, with `size.sidebar.gap` (8px) before each of
    // them.
    await expect(aside.height).toBe(300);
    const padding = 8;
    const indicator = 24;
    const gap = 8;
    const share = (aside.height - 2 * padding - indicator - 3 * gap) / 3;
    for (const [i, rect] of rects.entries()) {
      await expect(rect.height).toBeCloseTo(share, 1);
      await expect(rect.top).toBeCloseTo(aside.top + padding + indicator + gap + i * (share + gap), 1);
      await expect(rect.width).toBeCloseTo(aside.width - 2 * padding, 1);
    }
    // Never shorter than a finger: `size.touch-target.min` 44px.
    for (const button of buttons) await expect(getComputedStyle(button).minHeight).toBe("44px");
  },
};

/** The colours Chromium paints a button with, by its accessible name. */
function coloursOf(canvasElement: HTMLElement, name: string): { background: string; text: string } {
  const button = [...canvasElement.querySelectorAll<HTMLElement>("button")].find((b) => b.textContent === name);
  if (!button) throw new Error(`no button ${name}`);
  const style = getComputedStyle(button);
  return { background: style.backgroundColor, text: style.color };
}

export const QuitHasFixedColours: Story = {
  tags: ["!dev", "!autodocs"],
  play: async ({ canvasElement }) => {
    // `color.quit.background` #b23a48 and `color.quit.text` #ffffff, fixed in tokens.json.
    await expect(coloursOf(canvasElement, "Quit")).toEqual({ background: "rgb(178, 58, 72)", text: "rgb(255, 255, 255)" });
  },
};

export const QuitIgnoresAButtonTheme: Story = {
  tags: ["!dev", "!autodocs"],
  // slice-theme.json sets `color.button.background.rest` to #1e1e2e.
  decorators: [
    (Story) => (
      <PanelFrame theme={sliceTheme}>
        <Story />
      </PanelFrame>
    ),
  ],
  play: async ({ canvasElement }) => {
    // The theme reaches the other buttons…
    await expect(coloursOf(canvasElement, "Lock").background).toBe("rgb(30, 30, 46)");
    // …but not Quit.
    await expect(coloursOf(canvasElement, "Quit")).toEqual({ background: "rgb(178, 58, 72)", text: "rgb(255, 255, 255)" });
  },
};

export const LockToggledColours: Story = {
  tags: ["!dev", "!autodocs"],
  args: { locked: true },
  play: async ({ canvasElement }) => {
    // `color.button.background.toggled` #e0b05c and `color.button.text.toggled` #15161e.
    await expect(coloursOf(canvasElement, "Lock")).toEqual({ background: "rgb(224, 176, 92)", text: "rgb(21, 22, 30)" });
    // A button that is not toggled keeps the resting colours.
    await expect(coloursOf(canvasElement, "Switch side")).toEqual({ background: "rgb(38, 42, 59)", text: "rgb(230, 232, 240)" });
  },
};

/** Until the buttons' own transitions have run, so `axe` sees them at rest. */
async function atRest(canvasElement: HTMLElement): Promise<void> {
  await Promise.all(canvasElement.getAnimations({ subtree: true }).map((a) => a.finished));
}

export const QuitIsDimmedWhileLocked: Story = {
  tags: ["!dev", "!autodocs"],
  // Locked, Rust refuses Quit: it comes with `enabled: false`.
  args: { components: [lock, switchSide, { ...quit, enabled: false }], locked: true },
  play: async ({ canvas, canvasElement }) => {
    await atRest(canvasElement);
    const button = canvas.getByRole("button", { name: "Quit" });
    await expect(button).toHaveAttribute("aria-disabled", "true");
    await expect(getComputedStyle(button).opacity).toBe("0.45");
    // Dimmed, it keeps the fixed colours of `QuitHasFixedColours`.
    await expect(coloursOf(canvasElement, "Quit")).toEqual({ background: "rgb(178, 58, 72)", text: "rgb(255, 255, 255)" });
  },
};

export const AnUnavailableSidebarKeyIsDimmed: Story = {
  name: "Unavailable key",
  args: { components: [lock, { ...switchSide, enabled: false }, quit] },
  play: async ({ canvas, canvasElement, userEvent }) => {
    await atRest(canvasElement);
    const available = canvas.getByRole("button", { name: "Lock" });
    const unavailable = canvas.getByRole("button", { name: "Switch side" });
    // The key a press would not move is dimmed, and says so…
    await expect(unavailable).toHaveAttribute("aria-disabled", "true");
    await expect(getComputedStyle(unavailable).opacity).toBe("0.45");
    // …its neighbour is not…
    await expect(available).not.toHaveAttribute("aria-disabled");
    await expect(getComputedStyle(available).opacity).toBe("1");
    // …and it still presses: Rust, not the UI, decides what a press does.
    await expect(unavailable).not.toHaveAttribute("disabled");
    await userEvent.click(unavailable);
    await expect(invoke).toHaveBeenCalledWith("press", { componentId: "switch_side", viewKey: "root/p0" });
  },
};

/** A 4×4 PNG drawn in the story's own browser, as the backend would send it. */
function drawnPng(): string {
  const canvas = document.createElement("canvas");
  canvas.width = 4;
  canvas.height = 4;
  const context = canvas.getContext("2d");
  if (!context) throw new Error("no 2d context");
  context.fillStyle = "#e0b05c";
  context.fillRect(0, 0, 4, 4);
  return canvas.toDataURL("image/png");
}

export const IconOnly: Story = {
  name: "Icon only",
  args: { components: [hidingLabel(withIcon(lock, "t1i0")), switchSide, quit], locked: true },
  beforeEach: () => {
    usePanelStore.setState({ images: { t1i0: drawnPng() } });
  },
  play: async ({ canvas }) => {
    // The lock shows only its icon, and its label is still its name.
    const button = canvas.getByRole("button", { name: "Lock" });
    await expect(button).toHaveAttribute("aria-pressed", "true");
    const hidden = button.querySelector<HTMLElement>(".plinth-visually-hidden");
    if (!hidden) throw new Error("no .plinth-visually-hidden");
    await expect(getComputedStyle(hidden).clip).toBe("rect(0px, 0px, 0px, 0px)");
    const icon = button.querySelector<HTMLImageElement>("img.plinth-button__icon");
    if (!icon) throw new Error("no icon");
    await expect(icon.alt).toBe("");
    await waitFor(() => expect(icon.naturalWidth).toBe(4));
    // A button without an icon keeps its label, and nothing is painted on it.
    const switchButton = canvas.getByRole("button", { name: "Switch side" });
    await expect(switchButton.querySelector("img")).toBeNull();
    await expect(switchButton.querySelector(".plinth-button__label")).toBeVisible();
  },
};

/** An icon Plinth brings, as Rust sends a named one: an SVG stroked in `currentColor`, here a cross. */
const NAMED_ICON = `data:image/svg+xml;base64,${btoa(
  '<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><path d="M4 4 20 20M20 4 4 20"/></svg>',
)}`;

export const ANamedIconTakesTheToggledTextColour: Story = {
  tags: ["!dev", "!autodocs"],
  // The lock, toggled, with a named icon; Switch side with an icon from a file.
  args: {
    components: [hidingLabel({ ...withIcon(lock, "t1i0"), iconMask: true }), hidingLabel(withIcon(switchSide, "t1i1")), quit],
    locked: true,
  },
  beforeEach: () => {
    usePanelStore.setState({ images: { t1i0: NAMED_ICON, t1i1: drawnPng() } });
  },
  play: async ({ canvas }) => {
    const button = canvas.getByRole("button", { name: "Lock" });
    await expect(button).toHaveAttribute("aria-pressed", "true");
    const mask = button.querySelector<HTMLElement>("span.plinth-button__icon > span.plinth-button__icon--mask");
    if (!mask) throw new Error("no mask");
    await expect(button.querySelector("img")).toBeNull();
    await expect(getComputedStyle(mask).maskImage).toBe(`url("${NAMED_ICON}")`);
    // `color.button.text.toggled`, #15161e, as the toggled lock's text.
    await expect(getComputedStyle(button).color).toBe("rgb(21, 22, 30)");
    await expect(getComputedStyle(mask).backgroundColor).toBe("rgb(21, 22, 30)");
    // The icon from a file stays an image, alone in its button as the mask is, and as large.
    const file = canvas.getByRole("button", { name: "Switch side" }).querySelector<HTMLImageElement>("img.plinth-button__icon");
    if (!file) throw new Error("no icon");
    await waitFor(() => expect(file.naturalWidth).toBe(4));
    const [maskBox, fileBox] = [mask, file].map((el) => el.getBoundingClientRect());
    await expect(maskBox.width).toBeGreaterThan(0);
    await expect(maskBox.width).toBeCloseTo(fileBox.width, 1);
    await expect(maskBox.height).toBeCloseTo(fileBox.height, 1);
  },
};

/** A GIF of 4 × 4 in two frames, red then blue, as Rust sends an animated image. */
const ANIMATED_GIF =
  "data:image/gif;base64,R0lGODlhBAAEAIEAAMgoKChQyAAAAAAAACH/C05FVFNDQVBFMi4wAwEAAAAh+QQAMgAAACwAAAAABAAEAAACCgQIECBAgAABAgUAIfkEADIAAAAsAAAAAAQABAAAAgpMmDBhwoQJEyYFADs=";

export const AnAnimatedIconStandsStillWithReducedMotion: Story = {
  tags: ["!dev", "!autodocs"],
  args: { components: [withIcon(lock, "t1i0"), switchSide, quit] },
  beforeEach: () => {
    const view = viewWith([], { sidebar: [withIcon(lock, "t1i0"), switchSide, quit], motion: "reduced" });
    usePanelStore.setState({ view, images: { t1i0: ANIMATED_GIF, "t1i0-still": drawnPng() } });
  },
  play: async ({ canvas }) => {
    const icon = canvas.getByRole("button", { name: "Lock" }).querySelector<HTMLImageElement>("img.plinth-button__icon");
    if (!icon) throw new Error("no icon");
    // With `Reduce motion`, the first frame…
    await expect(icon.getAttribute("src")).toBe(usePanelStore.getState().images["t1i0-still"]);
    // …and the animation when the panel moves again.
    const view = usePanelStore.getState().view;
    if (view === null) throw new Error("no view");
    usePanelStore.setState({ view: { ...view, motion: "always" } });
    await waitFor(() => expect(icon.getAttribute("src")).toBe(ANIMATED_GIF));
  },
};

/** What a reading has in the sidebar, as Rust sends it: it is never pressed. */
const reading = (id: string, label: string): ComponentDto => ({ ...component(id, label), actionKind: "none", enabled: false });

/** The `danger` tone as Rust sends it, and a border of the button's own over it. */
const DRESSED = { ...defaultTheme.tones.danger, "--plinth-color-button-border": "#f2c14e" };

export const WithImagesToneAndColours: Story = {
  name: "Image, tone, colours",
  args: {
    components: [
      { ...withImage(lock, "t1i0"), style: DRESSED },
      { ...withIcon(withImage(switchSide, "t1i0"), "t1i1"), iconMask: true, style: { "--plinth-color-button-icon-rest": "#ffffff" } },
      quit,
    ],
  },
  beforeEach: () => {
    usePanelStore.setState({ images: { t1i0: drawnPng(), t1i1: NAMED_ICON } });
  },
  play: async ({ canvas, canvasElement }) => {
    await atRest(canvasElement);
    const button = canvas.getByRole("button", { name: "Lock" });
    const image = button.querySelector<HTMLImageElement>("img.plinth-button__image");
    if (!image) throw new Error("no image");
    await waitFor(() => expect(image.naturalWidth).toBe(4));
    // It fills the face, inside the border.
    const [face, drawn] = [button, image].map((el) => el.getBoundingClientRect());
    await expect(drawn.width).toBeCloseTo(face.width - 2, 0);
    await expect(drawn.height).toBeCloseTo(face.height - 2, 0);
    // The tone and, over it, what is the button's own; its neighbours keep the theme.
    await expect(coloursOf(canvasElement, "Lock")).toEqual({ background: "rgb(73, 29, 32)", text: "rgb(247, 227, 229)" });
    await expect(getComputedStyle(button).borderTopColor).toBe("rgb(242, 193, 78)");
    await expect(coloursOf(canvasElement, "Switch side").background).toBe("rgb(38, 42, 59)");
    // The name over an image is at the bottom, on its strip, as on a page; with an icon, over it all.
    const label = canvas.getByText("Lock").getBoundingClientRect();
    await expect(face.bottom - label.bottom).toBeLessThan(4);
    const both = canvas.getByRole("button", { name: "Switch side" });
    await expect(both.querySelector("img.plinth-button__image")).toBeVisible();
    await expect(both.querySelector(".plinth-button__icon")).toBeVisible();
    await expect(getComputedStyle(both.querySelector(".plinth-button__icon--mask")!).backgroundColor).toBe("rgb(255, 255, 255)");
  },
};

export const QuitWithALookOfItsOwn: Story = {
  name: "Quit, dressed",
  args: {
    components: [lock, { ...hidingLabel(withIcon(withImage(quit, "t1i0"), "t1i1")), style: { ...quit.style, "--plinth-color-button-background-rest": "#102030" } }],
  },
  beforeEach: () => {
    usePanelStore.setState({ images: { t1i0: drawnPng(), t1i1: drawnPng() } });
  },
  play: async ({ canvas, canvasElement, userEvent }) => {
    await atRest(canvasElement);
    // Its name is not seen, and it is still what it is called.
    const button = canvas.getByRole("button", { name: "Quit" });
    await expect(button.querySelector(".plinth-button__label")).toBeNull();
    await expect(button.querySelector("img.plinth-button__image")).toBeVisible();
    await expect(button.querySelector("img.plinth-button__icon")).toBeVisible();
    await expect(getComputedStyle(button).backgroundColor).toBe("rgb(16, 32, 48)");
    // However it looks, it asks.
    await userEvent.click(button);
    await expect(invoke).not.toHaveBeenCalledWith("press", expect.anything());
    await expect(usePanelStore.getState().quitPrompt).toEqual({ componentId: "quit", viewKey: "root/p0", touch: false });
  },
};

export const QuitWithoutALabel: Story = {
  tags: ["!dev", "!autodocs"],
  parameters: { language: "es" },
  // The template is in English, and says nothing of these two.
  args: {
    language: "en",
    components: [lock, { ...hidingLabel(withIcon(quit, "t1i0")), label: null }, { ...quit, id: "bye", label: " " }, { ...switchSide, label: null }],
  },
  beforeEach: () => {
    usePanelStore.setState({ images: { t1i0: drawnPng() } });
  },
  play: async ({ canvas }) => {
    // The word is Plinth's, in its language, and is not said to be in that of the template.
    const words = canvas.getAllByRole("button", { name: "Salir" });
    await expect(words).toHaveLength(2);
    for (const word of words) await expect(word).not.toHaveAttribute("lang");
    // The others are called as the template says, or by their id.
    await expect(canvas.getByRole("button", { name: "Lock" })).toHaveAttribute("lang", "en");
    await expect(canvas.getByRole("button", { name: "switch_side" })).toHaveAttribute("lang", "en");
  },
};

export const AReadoutKeepsItsHeight: Story = {
  tags: ["!dev", "!autodocs"],
  args: { components: [lock, reading("clock", "12:30"), withIcon(reading("cpu", "20 %"), "t1i0"), hidingLabel(withIcon(reading("ram", "8 GB"), "t1i0")), quit] },
  beforeEach: () => {
    usePanelStore.setState({ images: { t1i0: drawnPng() } });
  },
  play: async ({ canvas }) => {
    const heights = ["12:30", "20 %", "8 GB"].map((name) => canvas.getByRole("img", { name }).getBoundingClientRect().height);
    // Its line or its icon and the border: 19.2, 24 and 40 pixels, and 2 more. The rest is for the buttons.
    for (const [at, height] of [21.2, 26, 42].entries()) await expect(heights[at], String(at)).toBeCloseTo(height, 0);
    const icons = ["20 %", "8 GB"].map((name) => canvas.getByRole("img", { name }).querySelector(".plinth-button__icon")!.getBoundingClientRect());
    await expect(icons.map(({ width }) => Math.round(width))).toEqual([24, 40]);
    const [first, second] = ["Lock", "Quit"].map((name) => canvas.getByRole("button", { name }).getBoundingClientRect().height);
    await expect(first).toBeCloseTo(second, 1);
  },
};

/** What Rust sends of a button whose state for being on has an image, a tone and a border of its own. */
const wornOn = (button: ComponentDto): ComponentDto => ({
  ...withIcon(withImage(button, "t1i0"), "t1i1"),
  iconMask: true,
  style: { ...asToggled(defaultTheme.tones.success), "--plinth-color-button-border": "#f2c14e" },
});

/** Checks that the button `name` is painted with what it has of its own for being on, and says that it is on. */
async function isWornOn(canvasElement: HTMLElement, name: string): Promise<void> {
  await atRest(canvasElement);
  const button = [...canvasElement.querySelectorAll<HTMLElement>("button")].find((one) => one.textContent === name);
  if (!button) throw new Error(`no button ${name}`);
  // Not only by its colour: a screen reader is told too.
  await expect(button).toHaveAttribute("aria-pressed", "true");
  // The tone `success`, and not the colours the theme gives to what is on.
  await expect(coloursOf(canvasElement, name)).toEqual({ background: "rgb(29, 73, 44)", text: "rgb(227, 247, 234)" });
  await expect(getComputedStyle(button).borderTopColor).toBe("rgb(242, 193, 78)");
  await expect(getComputedStyle(button.querySelector(".plinth-button__icon--mask")!).backgroundColor).toBe("rgb(227, 247, 234)");
  await expect(button.querySelector("img.plinth-button__image")).toBeVisible();
}

export const LockedWithALookOfItsOwn: Story = {
  name: "Lock on, dressed",
  args: { components: [wornOn({ ...lock, label: "Locked" }), mouse, quit], locked: true, mouseGuard: false },
  beforeEach: () => {
    usePanelStore.setState({ images: { t1i0: drawnPng(), t1i1: NAMED_ICON } });
  },
  play: async ({ canvas, canvasElement }) => {
    await isWornOn(canvasElement, "Locked");
    // The mouse is another thing, and is not on.
    await expect(canvas.getByRole("button", { name: "Mouse" })).toHaveAttribute("aria-pressed", "false");
    await expect(coloursOf(canvasElement, "Mouse").background).toBe("rgb(38, 42, 59)");
  },
};

export const MouseKeptOffWithALookOfItsOwn: Story = {
  name: "Mouse on, dressed",
  args: { components: [lock, wornOn({ ...mouse, label: "Kept off" }), quit], locked: false, mouseGuard: true },
  beforeEach: () => {
    usePanelStore.setState({ images: { t1i0: drawnPng(), t1i1: NAMED_ICON } });
  },
  play: async ({ canvas, canvasElement }) => {
    await isWornOn(canvasElement, "Kept off");
    await expect(canvas.getByRole("button", { name: "Lock" })).toHaveAttribute("aria-pressed", "false");
  },
};
