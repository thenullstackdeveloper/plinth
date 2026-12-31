import type { Meta, StoryObj } from "@storybook/react-vite";
import type { CSSProperties } from "react";
import { expect, fn } from "storybook/test";

import { usePanelStore } from "../store/panelStore";
import defaultTheme from "../testing/fixtures/themes/default.json";
import { appComponent, component, hidingLabel, holdComponent, withIcon, withLongPress } from "../testing/views";
import { themeStyle } from "../theme";
import { PanelButton } from "./PageView";

// The states of a `PanelButton`, one story each: at rest, toggled on and
// off, unavailable, with a long press, keeping a key held or a loop
// running, with a tone, as Quit, with an icon and the chip behind it, with
// its label hidden, and as a readout with no tap. A line comment, not a doc
// comment: the docs page takes its description from the component's own.
const meta = {
  title: "Components/PanelButton",
  component: PanelButton,
  // A docs page with the description of the component and of each prop.
  tags: ["autodocs"],
  args: { component: component("key", "Key"), label: "Key", allowImage: true, onPress: fn() },
  // The type by its name: spelt out, its fields and their comments fill one cell of the table.
  argTypes: { component: { table: { type: { summary: "ComponentDto" } } } },
  decorators: [
    // A key of the panel: `Medium`, 80px high, and wide enough for its label.
    (Story) => (
      <div style={{ display: "grid", width: 160, height: 80, margin: 16 }}>
        <Story />
      </div>
    ),
  ],
  beforeEach: () => {
    usePanelStore.setState({ ...usePanelStore.getInitialState() }, true);
  },
} satisfies Meta<typeof PanelButton>;

export default meta;
type Story = StoryObj<typeof meta>;

/** `#rrggbb` as Chromium reports a colour it painted. */
function rgb(hex: string | undefined): string {
  if (hex === undefined) throw new Error("no colour");
  const [r, g, b] = [1, 3, 5].map((i) => parseInt(hex.slice(i, i + 2), 16));
  return `rgb(${r}, ${g}, ${b})`;
}

const vars = defaultTheme.vars;

export const Rest: Story = {
  name: "Rest",
  play: async ({ canvas }) => {
    const button = canvas.getByRole("button", { name: "Key" });
    await expect(button).not.toHaveAttribute("aria-pressed");
    await expect(getComputedStyle(button).backgroundColor).toBe(rgb(vars["--plinth-color-button-background-rest"]));
  },
};

export const Presses: Story = {
  tags: ["!dev", "!autodocs"],
  play: async ({ args, canvas, userEvent }) => {
    await userEvent.click(canvas.getByRole("button", { name: "Key" }));
    await expect(args.onPress).toHaveBeenCalledWith(false);
  },
};

export const ToggledOn: Story = {
  name: "Toggled on",
  args: { pressed: true },
  play: async ({ canvas }) => {
    const button = canvas.getByRole("button", { name: "Key" });
    await expect(button).toHaveAttribute("aria-pressed", "true");
    await expect(getComputedStyle(button).backgroundColor).toBe(rgb(vars["--plinth-color-button-background-toggled"]));
    await expect(getComputedStyle(button).color).toBe(rgb(vars["--plinth-color-button-text-toggled"]));
  },
};

export const ToggledOff: Story = {
  tags: ["!dev", "!autodocs"],
  args: { pressed: false },
  play: async ({ canvas }) => {
    await expect(canvas.getByRole("button", { name: "Key" })).toHaveAttribute("aria-pressed", "false");
  },
};

export const Unavailable: Story = {
  tags: ["!dev", "!autodocs"],
  args: { component: { ...component("key", "Key"), enabled: false } },
  play: async ({ canvas, canvasElement }) => {
    await Promise.all(canvasElement.getAnimations({ subtree: true }).map((a) => a.finished));
    const button = canvas.getByRole("button", { name: "Key" });
    await expect(button).toHaveAttribute("aria-disabled", "true");
    await expect(getComputedStyle(button).opacity).toBe("0.45");
  },
};

export const WithLongPress: Story = {
  tags: ["!dev", "!autodocs"],
  args: { component: withLongPress(component("key", "Key")) },
  play: async ({ canvas }) => {
    const button = canvas.getByRole("button", { name: "Key" });
    await expect(button).toHaveClass("plinth-button--long-press");
    await expect(button.querySelector(".plinth-button__long-press")).not.toBeNull();
  },
};

export const HoldingAKey: Story = {
  tags: ["!dev", "!autodocs"],
  args: { component: holdComponent("key", "Key", true) },
  play: async ({ canvas }) => {
    const button = canvas.getByRole("button", { name: "Key" });
    await expect(button).toHaveAttribute("data-active", "hold");
    await expect(button).toHaveAttribute("data-active-effect", "glow");
    await expect(getComputedStyle(button).borderTopColor).toBe(rgb(vars["--plinth-color-button-background-toggled"]));
  },
};

export const RunningALoop: Story = {
  tags: ["!dev", "!autodocs"],
  args: { component: { ...component("key", "Key"), active: { kind: "loop", everyMs: 1000 } } },
  play: async ({ canvas }) => {
    const button = canvas.getByRole("button", { name: "Key" });
    await expect(button).toHaveAttribute("data-active", "loop");
    await expect(button).toHaveAttribute("data-active-effect", "pulse");
    await expect(button.style.getPropertyValue("--rt-loop-period")).toBe("1000ms");
  },
};

export const WithATone: Story = {
  name: "Tone",
  // The `style` Rust sends for a button with `tone: danger`.
  args: { style: themeStyle(defaultTheme.tones.danger) },
  play: async ({ canvas }) => {
    const button = canvas.getByRole("button", { name: "Key" });
    const danger = defaultTheme.tones.danger;
    await expect(getComputedStyle(button).backgroundColor).toBe(rgb(danger["--plinth-color-button-background-rest"]));
    await expect(getComputedStyle(button).color).toBe(rgb(danger["--plinth-color-button-text-rest"]));
    await expect(getComputedStyle(button).borderTopColor).toBe(rgb(danger["--plinth-color-button-border"]));
  },
};

export const TranslucentBackground: Story = {
  tags: ["!dev", "!autodocs"],
  // A key at half its opacity, as a template's `style` writes it.
  args: { style: themeStyle({ "--plinth-color-button-background-rest": "#262a3b80" }) },
  play: async ({ canvas }) => {
    const button = canvas.getByRole("button", { name: "Key" });
    await expect(getComputedStyle(button).backgroundColor).toBe("rgba(38, 42, 59, 0.5)");
  },
};

export const Quit: Story = {
  name: "Quit",
  args: { component: appComponent("quit", "Quit", "quit"), label: "Quit", style: themeStyle(defaultTheme.quit) },
  play: async ({ canvas }) => {
    const button = canvas.getByRole("button", { name: "Quit" });
    await expect(getComputedStyle(button).backgroundColor).toBe(rgb(vars["--plinth-color-quit-background"]));
    await expect(getComputedStyle(button).color).toBe(rgb(vars["--plinth-color-quit-text"]));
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

export const WithAnIcon: Story = {
  name: "Icon",
  args: { component: withIcon(component("key", "Key"), "t1i0") },
  beforeEach: () => {
    usePanelStore.setState({ images: { t1i0: drawnPng() } });
  },
  play: async ({ canvas }) => {
    const button = canvas.getByRole("button", { name: "Key" });
    await expect(button).toHaveClass("plinth-button--icon");
    await expect(button.querySelector("img.plinth-button__icon")).not.toBeNull();
  },
};

/** An icon Plinth brings by name, as Rust sends one: an SVG inlined as `data:`. */
const NAMED_ICON = `data:image/svg+xml;base64,${btoa(
  '<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><path d="M4 4 20 20M20 4 4 20"/></svg>',
)}`;

export const IconColour: Story = {
  tags: ["!dev", "!autodocs"],
  // A named icon in a colour of its own, as a `style` writes it, at rest
  // and on a toggle that is on.
  args: {
    component: { ...withIcon(component("key", "Key"), "t1i0"), iconMask: true },
    style: themeStyle({ "--plinth-color-button-icon-rest": "#e0b05c" }),
  },
  render: (args) => (
    <>
      <PanelButton {...args} />
      <PanelButton {...args} component={{ ...args.component, id: "lock", label: "Lock" }} label="Lock" pressed />
    </>
  ),
  beforeEach: () => {
    usePanelStore.setState({ images: { t1i0: NAMED_ICON } });
  },
  play: async ({ canvas }) => {
    const button = canvas.getByRole("button", { name: "Key" });
    const glyph = button.querySelector<HTMLElement>(".plinth-button__icon--mask");
    if (glyph === null) throw new Error("no named icon");
    // The glyph takes the icon's colour; the label keeps the theme's text.
    await expect(getComputedStyle(glyph).backgroundColor).toBe("rgb(224, 176, 92)");
    await expect(getComputedStyle(button).color).toBe(rgb(vars["--plinth-color-button-text-rest"]));
    // On a toggle that is on, the toggled icon colour.
    const lock = canvas.getByRole("button", { name: "Lock" });
    await expect(lock).toHaveAttribute("aria-pressed", "true");
    const toggled = lock.querySelector<HTMLElement>(".plinth-button__icon--mask");
    if (toggled === null) throw new Error("no named icon on the toggle");
    await expect(getComputedStyle(toggled).backgroundColor).toBe(rgb(vars["--plinth-color-button-icon-toggled"]));
  },
};

export const LabelShadow: Story = {
  tags: ["!dev", "!autodocs"],
  // `color.label.shadow` black at 70 %, as a theme writes it, under a
  // label beside a named icon and under one beside an icon from a file.
  args: {
    component: { ...withIcon(component("key", "Key"), "t1i0"), iconMask: true },
    style: themeStyle({ "--plinth-color-label-shadow": "#000000b3" }),
  },
  render: (args) => (
    <>
      <PanelButton {...args} />
      <PanelButton {...args} component={withIcon(component("browser", "Browser"), "t1i1")} label="Browser" />
    </>
  ),
  beforeEach: () => {
    usePanelStore.setState({ images: { t1i0: NAMED_ICON, t1i1: drawnPng() } });
  },
  play: async ({ canvas }) => {
    const button = canvas.getByRole("button", { name: "Key" });
    const label = button.querySelector<HTMLElement>(".plinth-button__label");
    const box = button.querySelector<HTMLElement>(".plinth-button__icon");
    const glyph = button.querySelector<HTMLElement>(".plinth-button__icon > .plinth-button__icon--mask");
    const file = canvas.getByRole("button", { name: "Browser" }).querySelector<HTMLElement>("img.plinth-button__icon");
    if (label === null || box === null || glyph === null || file === null) throw new Error("a part is missing");
    // Its colour, 1px down and blurred over 3px.
    await expect(getComputedStyle(label).textShadow).toBe("rgba(0, 0, 0, 0.7) 0px 1px 3px");
    // The same shadow on the icon's box, for either kind of icon; on the
    // glyph itself the mask would cut it off.
    await expect(getComputedStyle(box).filter).toBe("drop-shadow(rgba(0, 0, 0, 0.7) 0px 1px 3px)");
    await expect(getComputedStyle(file).filter).toBe("drop-shadow(rgba(0, 0, 0, 0.7) 0px 1px 3px)");
    await expect(getComputedStyle(glyph).filter).toBe("none");
  },
};

export const NoLabelShadowByDefault: Story = {
  tags: ["!dev", "!autodocs"],
  // The `default` theme: its `color.label.shadow` is transparent, so no shadow shows.
  play: async ({ canvas }) => {
    const label = canvas.getByRole("button", { name: "Key" }).querySelector<HTMLElement>(".plinth-button__label");
    if (label === null) throw new Error("no label");
    await expect(getComputedStyle(label).textShadow).toMatch(/^rgba\(0, 0, 0, 0\) /);
  },
};

export const HaloAndShadow: Story = {
  tags: ["!dev", "!autodocs"],
  // A cyan halo at half its opacity and a black shadow at 45 %, as a theme
  // writes them, with a red halo for a toggle that is on: on a key, on the
  // lock while it is on, and on Quit, whose own colours make them transparent.
  args: {
    style: themeStyle({
      "--plinth-color-button-halo-rest": "#39e3ff80",
      "--plinth-color-button-halo-toggled": "#ff4d63",
      "--plinth-color-button-shadow": "#00000073",
      "--plinth-size-button-halo": "12px",
    }),
  },
  render: (args) => (
    <>
      <PanelButton {...args} />
      <PanelButton {...args} component={component("lock", "Lock")} label="Lock" pressed />
      <PanelButton
        {...args}
        component={appComponent("quit", "Quit", "quit")}
        label="Quit"
        style={{ ...args.style, ...themeStyle(defaultTheme.quit) }}
      />
    </>
  ),
  play: async ({ canvas }) => {
    const shadow = (name: string) => getComputedStyle(canvas.getByRole("button", { name })).boxShadow;
    // The shadow it casts, 4px down, and its halo all around.
    await expect(shadow("Key")).toContain("rgba(0, 0, 0, 0.45) 0px 4px 12px");
    await expect(shadow("Key")).toContain("rgba(57, 227, 255, 0.5) 0px 0px 12px");
    // A toggle that is on takes the toggled halo, and keeps the shadow.
    await expect(shadow("Lock")).toContain("rgb(255, 77, 99) 0px 0px 12px");
    await expect(shadow("Lock")).toContain("rgba(0, 0, 0, 0.45) 0px 4px 12px");
    // Quit starts with none that is seen. It took none whatever it said: now a tone or a colour of its own gives it one.
    await expect(shadow("Quit").match(/rgba?\([^)]*\)/g)).toEqual(["rgba(0, 0, 0, 0)", "rgba(0, 0, 0, 0)"]);
  },
};

export const BackdropBlur: Story = {
  tags: ["!dev", "!autodocs"],
  // The blur of a key of glass, as a theme writes it: on a key, on a sidebar
  // button such as the lock, and on Quit, which took none.
  args: { style: themeStyle({ "--plinth-size-button-backdrop-blur": "14px" }) },
  render: (args) => (
    <>
      <PanelButton {...args} />
      <PanelButton {...args} component={appComponent("lock", "Lock", "toggle_lock")} label="Lock" />
      <PanelButton {...args} component={appComponent("quit", "Quit", "quit")} label="Quit" />
    </>
  ),
  play: async ({ canvas }) => {
    const blur = (name: string) => getComputedStyle(canvas.getByRole("button", { name })).backdropFilter;
    await expect(blur("Key")).toBe("blur(14px)");
    await expect(blur("Lock")).toBe("blur(14px)");
    await expect(blur("Quit")).toBe("blur(14px)");
  },
};

/** The box of `element`, which must be there. */
function boxOf(element: Element | null | undefined): DOMRect {
  if (element === null || element === undefined) throw new Error("no element");
  return element.getBoundingClientRect();
}

export const IconChip: Story = {
  tags: ["!dev", "!autodocs"],
  // A green chip at 22 % behind the icon, as a theme or a `style` writes it,
  // and an amber one for a toggle that is on: next to the label as in the
  // sidebar, on the lock while it is on with an icon Plinth brings, on a
  // readout, on a fixed page key and on a key that fills the screen; a key
  // with no icon has none.
  args: {
    component: withIcon(component("key", "Key"), "t1i0"),
    style: themeStyle({
      "--plinth-color-button-chip-background-rest": "#7fe6a838",
      "--plinth-color-button-chip-background-toggled": "#e0b05c",
    }),
  },
  render: (args) => (
    <div style={{ display: "flex", flexDirection: "column", gap: 8 }}>
      <div style={{ display: "grid", width: 160, height: 80 }}>
        <PanelButton {...args} />
      </div>
      <div style={{ display: "grid", width: 160, height: 80 }}>
        <PanelButton
          {...args}
          component={{ ...withIcon(component("lock", "Lock"), "t1i1"), iconMask: true }}
          label="Lock"
          pressed
        />
      </div>
      <div style={{ display: "grid", width: 160, height: 80 }}>
        <PanelButton {...args} component={{ ...withIcon(component("cpu", "CPU"), "t1i0"), actionKind: "none" }} label="CPU" />
      </div>
      <div className="page-slide" style={{ display: "grid", width: 80, height: 80, "--rt-key-size": "80px" } as CSSProperties}>
        <PanelButton {...args} component={withIcon(component("fixed", "Fixed"), "t1i0")} label="Fixed" />
      </div>
      <div className="page-slide">
        <div data-mode="fill" style={{ display: "grid", width: 160, height: 160 }}>
          <PanelButton {...args} component={withIcon(component("fill", "Fill"), "t1i0")} label="Fill" />
        </div>
      </div>
      <div style={{ display: "grid", width: 160, height: 80 }}>
        <PanelButton {...args} component={component("plain", "Plain")} label="Plain" />
      </div>
    </div>
  ),
  beforeEach: () => {
    usePanelStore.setState({ images: { t1i0: drawnPng(), t1i1: NAMED_ICON } });
  },
  play: async ({ canvas }) => {
    const keys: [string, "button" | "img"][] = [
      ["Key", "button"],
      ["Lock", "button"],
      ["CPU", "img"],
      ["Fixed", "button"],
      ["Fill", "button"],
    ];
    for (const [name, role] of keys) {
      const key = canvas.getByRole(role, { name });
      const chip = key.querySelector<HTMLElement>(".plinth-button__chip");
      if (chip === null) throw new Error(`no chip on ${name}`);
      const icon = chip.nextElementSibling;
      // Right before the icon, and drawn under it: no z-index over it, and
      // the icon, positioned too, painted after it.
      await expect(icon).toHaveClass("plinth-button__icon");
      await expect(chip).toHaveAttribute("aria-hidden", "true");
      await expect(getComputedStyle(chip).zIndex).toBe("auto");
      await expect(getComputedStyle(chip).position).toBe("absolute");
      if (icon === null) throw new Error(`no icon on ${name}`);
      await expect(getComputedStyle(icon).position).toBe("relative");
      // A circle 140 % of the icon's box, centred on it.
      await expect(getComputedStyle(chip).borderRadius).toBe("50%");
      const [c, i] = [boxOf(chip), boxOf(icon)];
      await expect(i.width).toBeGreaterThan(0);
      await expect(Math.abs(c.width - i.width * 1.4)).toBeLessThanOrEqual(1);
      await expect(Math.abs(c.height - i.height * 1.4)).toBeLessThanOrEqual(1);
      await expect(Math.abs(c.left + c.width / 2 - (i.left + i.width / 2))).toBeLessThanOrEqual(1);
      await expect(Math.abs(c.top + c.height / 2 - (i.top + i.height / 2))).toBeLessThanOrEqual(1);
      // Its colour: the toggled one on the lock, which is on.
      await expect(getComputedStyle(chip).backgroundColor).toBe(
        name === "Lock" ? "rgb(224, 176, 92)" : "rgba(127, 230, 168, 0.22)",
      );
    }
    // A key with no icon has no chip.
    await expect(canvas.getByRole("button", { name: "Plain" }).querySelector(".plinth-button__chip")).toBeNull();
  },
};

export const LabelHidden: Story = {
  tags: ["!dev", "!autodocs"],
  args: { component: hidingLabel(withIcon(component("key", "Key"), "t1i0")) },
  beforeEach: () => {
    usePanelStore.setState({ images: { t1i0: drawnPng() } });
  },
  play: async ({ canvas }) => {
    // Hidden from view, the label is still the button's name.
    const button = canvas.getByRole("button", { name: "Key" });
    await expect(button.querySelector(".plinth-visually-hidden")).not.toBeNull();
  },
};

export const Readout: Story = {
  tags: ["!dev", "!autodocs"],
  // A button with no tap: it only shows the value Rust reads.
  args: { component: { ...component("fps", "60 fps"), actionKind: "none" }, label: "60 fps" },
  play: async ({ canvas }) => {
    await expect(canvas.queryByRole("button")).toBeNull();
    await expect(canvas.getByRole("img", { name: "60 fps" })).toHaveAttribute("data-readout");
  },
};
