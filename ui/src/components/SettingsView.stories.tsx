import type { Meta, StoryObj } from "@storybook/react-vite";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { expect, mocked, waitFor, within } from "storybook/test";

import type {
  ContrastFailure,
  Display,
  DisplaySettings,
  KeySize,
  LayoutMode,
  MotionMode,
  RenderView,
  SidebarSide,
  WidgetCheck,
} from "../adapters/panelApi";
import { usePanelStore } from "../store/panelStore";
import { desktopPanel } from "../testing/desktop";
import { playWithATouchScreen } from "../testing/docsPlay";
import defaultTheme from "../testing/fixtures/themes/default.json";
import { named } from "../testing/templates";
import { appComponent, component, inRow, viewWith } from "../testing/views";
import { LANGUAGES } from "../texts/languages";
import { SettingsApp } from "./App";

const DISPLAY1 = "\\\\.\\DISPLAY1";
const DISPLAY2 = "\\\\.\\DISPLAY2";

const twoDisplays: Display[] = [
  { id: DISPLAY1, name: "DISPLAY1", x: 0, y: 0, width: 1920, height: 1080, scale: 1, primary: true },
  { id: DISPLAY2, name: "DISPLAY2", x: 1920, y: 0, width: 2560, height: 1440, scale: 1, primary: false },
];

/** A very wide main display, one above it and a low touch screen under it. */
const threeDisplays: Display[] = [
  { id: DISPLAY1, name: "DISPLAY1", x: 0, y: 0, width: 5120, height: 1440, scale: 1, primary: true },
  { id: "\\\\.\\DISPLAY6", name: "DISPLAY6", x: 0, y: -1080, width: 1920, height: 1080, scale: 1, primary: false },
  { id: DISPLAY2, name: "DISPLAY2", x: 1528, y: 1440, width: 1920, height: 480, scale: 1, primary: false },
];

/** The two displays of `twoDisplays`, by the name the map gives them. */
const MAIN = "DISPLAY1, 1920 × 1080, main display";
const SECOND = "DISPLAY2, 2560 × 1440";

/** What is saved before the user chooses: the window on the main display. */
const byDefault: Omit<
  DisplaySettings,
  "keyInUse" | "keysThatFit" | "templateSetsKeys" | "fitRows" | "fitCols" | "panelWidth" | "panelHeight" | "placed"
> = {
  monitor: null,
  fullScreen: false,
  keySize: "medium",
  layout: "fill",
  motion: "always",
  movingPictures: "quality",
  keepMouseOff: true,
  keepWindowsOff: true,
  sidebarSide: "right",
  onScreen: true,
};

/** The rows, and the keys in a row, that fit the window with keys of each size. */
const FITS: Record<KeySize, Pick<DisplaySettings, "fitRows" | "fitCols">> = {
  small: { fitRows: 4, fitCols: 10 },
  medium: { fitRows: 3, fitCols: 8 },
  large: { fitRows: 2, fitCols: 7 },
};

/**
 * The key size the panel uses, with a template that fits the sizes `keysThatFit`, every one when
 * absent, and what fits with it.
 */
function inUse({
  layout,
  keySize,
  keysThatFit = ["small", "medium", "large"],
}: Pick<DisplaySettings, "layout" | "keySize"> & Partial<Pick<DisplaySettings, "keysThatFit">>) {
  const upToChosen = (["large", "medium"] as const).slice(keySize === "large" ? 0 : keySize === "medium" ? 1 : 2);
  const keyInUse: KeySize =
    layout === "fill" ? "small" : (upToChosen.find((size) => keysThatFit.includes(size)) ?? "small");
  return { keyInUse, ...FITS[keyInUse] };
}

/** The arguments of the last `cmd` the view sent. */
function lastCall(cmd: string): unknown {
  return mocked(invoke).mock.calls.filter(([c]) => c === cmd).at(-1)?.[1];
}

/** The settings the backend holds now: the commands change them, and so does `fromThePanel`. */
let settings: DisplaySettings;

/** What `template_checks` answers, with no languages: the pairs of the active template's colours that fall short. */
let checks: ContrastFailure[] = [];

/** And what it says of its widgets. */
let widgetChecks: WidgetCheck[] = [];

/** The handlers of each event the view listens to, by event name. */
let handlers: Record<string, (() => void)[]> = {};

/** The panel, as `render_state` answers it: two keys and the sidebar on the side of the settings. */
const panelNow = () =>
  viewWith([inRow([component("volume_up", "Volume up"), component("browser", "Browser")])], {
    sidebar: [appComponent("lock", "Lock", "toggle_lock"), appComponent("quit", "Quit", "quit", 1)],
    sidebarSide: settings.sidebarSide,
  });

/** A press on the panel changes `patch` of the settings and tells the view so, as Rust does. */
function fromThePanel(patch: Partial<DisplaySettings>) {
  settings = { ...settings, ...patch };
  for (const handler of handlers["settings-changed"] ?? []) handler();
}

/**
 * The backend as the Tauri commands answer: `set_display_settings`,
 * `set_key_size`, `set_layout`, `set_motion`, `set_moving_pictures`, `set_keep_mouse_off`,
 * `set_keep_windows_off`, `set_panel_on_screen` and `set_sidebar_side` save what they get and answer with all the settings, or
 * throw `failSet` when it is given; `template_checks` answers `checks` and `widgetChecks`,
 * `list_templates` the built-in `desktop/`, on the panel, and
 * `default_theme` the default theme. The panel is where the choice puts it,
 * or the window on the main display when that one is missing, unless `saved`
 * says where it is, and as large as its display in full screen; its keys are
 * the ones `inUse` says, and every size fits unless `saved` says which;
 * `render_state` answers `panelNow`, with no images, unless `panel` is given.
 */
function backend(
  displays: Display[],
  saved: Partial<DisplaySettings> = {},
  failSet?: string,
  panel?: { view: RenderView; images: Record<string, string>; looks: Record<string, string> },
  followsApplications = false,
) {
  const placedFor = ({ monitor, fullScreen }: Pick<DisplaySettings, "monitor" | "fullScreen">) =>
    monitor !== null && displays.some((display) => display.id === monitor)
      ? { monitor, fullScreen }
      : { monitor: displays.find((display) => display.primary)?.id ?? null, fullScreen: false };
  const sizeAt = ({ monitor, fullScreen }: DisplaySettings["placed"]) => {
    const on = fullScreen ? displays.find((display) => display.id === monitor) : undefined;
    return { panelWidth: on?.width ?? 900, panelHeight: on?.height ?? 300 };
  };
  const choice = { ...byDefault, ...saved };
  const placed = saved.placed ?? placedFor(choice);
  const keys = { keysThatFit: ["small", "medium", "large"] as KeySize[], templateSetsKeys: false };
  settings = { ...keys, ...inUse(choice), ...choice, ...sizeAt(placed), placed };
  mocked(invoke).mockImplementation(async (cmd: string, args?: unknown) => {
    if (cmd === "default_theme") return defaultTheme.vars;
    if (cmd === "list_displays") return displays;
    if (cmd === "display_settings") return settings;
    if (cmd === "render_state") return panel?.view ?? panelNow();
    if (cmd === "template_images") return panel?.images ?? {};
    if (cmd === "widget_looks") return panel?.looks ?? {};
    if (cmd === "list_templates") {
      const desktop = named("builtin:desktop/", "Night Shift");
      return { active: desktop, app: null, waiting: null, locked: false, panelOff: !settings.onScreen, question: null, builtin: [desktop], user: [], embedded: "Desktop" };
    }
    if (cmd === "list_applications") return { supported: followsApplications, applications: [], error: null };
    if (cmd === "set_display_settings") {
      if (failSet !== undefined) throw failSet;
      const { monitor, fullScreen } = args as Pick<DisplaySettings, "monitor" | "fullScreen">;
      const at = placedFor({ monitor, fullScreen });
      settings = { ...settings, monitor, fullScreen, ...sizeAt(at), placed: at };
      return settings;
    }
    if (cmd === "set_key_size") {
      if (failSet !== undefined) throw failSet;
      settings = { ...settings, keySize: (args as { keySize: KeySize }).keySize };
      settings = { ...settings, ...inUse(settings) };
      return settings;
    }
    if (cmd === "set_layout") {
      if (failSet !== undefined) throw failSet;
      settings = { ...settings, layout: (args as { layout: LayoutMode }).layout };
      settings = { ...settings, ...inUse(settings) };
      return settings;
    }
    if (cmd === "template_checks") return { contrast: checks, languages: [], widgets: widgetChecks };
    if (cmd === "set_motion") {
      if (failSet !== undefined) throw failSet;
      settings = { ...settings, motion: (args as { motion: MotionMode }).motion };
      return settings;
    }
    if (cmd === "set_moving_pictures") {
      if (failSet !== undefined) throw failSet;
      settings = { ...settings, ...(args as Pick<DisplaySettings, "movingPictures">) };
      return settings;
    }
    if (cmd === "set_keep_mouse_off") {
      if (failSet !== undefined) throw failSet;
      settings = { ...settings, keepMouseOff: (args as { on: boolean }).on };
      return settings;
    }
    if (cmd === "set_keep_windows_off") {
      if (failSet !== undefined) throw failSet;
      settings = { ...settings, keepWindowsOff: (args as { on: boolean }).on };
      return settings;
    }
    if (cmd === "set_panel_on_screen") {
      if (failSet !== undefined) throw failSet;
      settings = { ...settings, onScreen: (args as { on: boolean }).on };
      return settings;
    }
    if (cmd === "set_sidebar_side") {
      if (failSet !== undefined) throw failSet;
      settings = { ...settings, sidebarSide: (args as { side: SidebarSide }).side };
      return settings;
    }
    throw new Error(`unexpected command ${cmd}`);
  });
}

const meta = {
  title: "Views/SettingsView",
  // The whole window, as it opens: SettingsView, and the foot that says why a
  // change was refused.
  component: SettingsApp,
  parameters: { window: "settings" },
  beforeEach: () => {
    usePanelStore.setState(usePanelStore.getInitialState(), true);
    mocked(invoke).mockReset();
    checks = [];
    widgetChecks = [];
    handlers = {};
    mocked(listen).mockReset();
    mocked(listen).mockImplementation(async (event, handler) => {
      (handlers[event] ??= []).push(() => handler({ event, id: 1, payload: null }));
      return () => {};
    });
    backend(twoDisplays);
  },
} satisfies Meta<typeof SettingsApp>;

export default meta;
type Story = StoryObj<typeof meta>;

export const TwoDisplays: Story = {
  name: "Two displays",
  play: async ({ canvas, canvasElement }) => {
    const map = await canvas.findByRole("group", { name: "Where the panel goes" });
    await expect(map).toBeVisible();
    // In the settings window, 1040 × 660, not in the panel's frame.
    await expect(map.closest(".panel")).toBeNull();
    const frame = canvasElement.querySelector("main.settings-window")!.getBoundingClientRect();
    await expect([frame.width, frame.height]).toEqual([1040, 660]);
    await expect(canvas.getByRole("radio", { name: MAIN })).toBeChecked();
    await expect(canvas.getByRole("radio", { name: SECOND })).not.toBeChecked();
    await expect(canvas.getByRole("radio", { name: "Window" })).toBeChecked();
    await expect(canvas.getByRole("radio", { name: "Full screen" })).toBeEnabled();
    await expect(canvas.getByText("Window on DISPLAY1")).toBeVisible();
    // The map at the left, and the settings at its right, in this order.
    // The groups of the templates, over both, are not settings.
    const groups = canvas.getAllByRole("group").filter((group) => group !== map && group.closest("select") === null);
    await expect(groups.map((group) => group.querySelector("legend")?.textContent)).toEqual([
      "Show as",
      "Sidebar side",
      "Layout",
      "Key size",
    ]);
    // The animations, a list, go under them.
    const animations = canvas.getByRole("combobox", { name: "Animations" });
    await expect(animations.getBoundingClientRect().top).toBeGreaterThan(groups.at(-1)!.getBoundingClientRect().bottom);
    for (const group of [...groups, animations]) {
      await expect(group.getBoundingClientRect().left).toBeGreaterThan(map.getBoundingClientRect().right);
    }
    // The panel, small, under the line that says where it is, inside its column.
    await waitFor(() => expect(canvasElement.querySelector(".panel-miniature .panel")).not.toBeNull());
    const small = canvasElement.querySelector(".panel-miniature")!.getBoundingClientRect();
    const column = canvasElement.querySelector(".settings-window__map")!.getBoundingClientRect();
    await expect(small.top).toBeGreaterThanOrEqual(canvas.getByText("Window on DISPLAY1").getBoundingClientRect().bottom);
    await expect(small.bottom).toBeLessThanOrEqual(column.bottom);
    await expect(small.left).toBeGreaterThanOrEqual(column.left);
    await expect(small.right).toBeLessThanOrEqual(column.right);
    await expect(Math.abs(small.width / small.height - 3)).toBeLessThan(0.05);
  },
};

export const OneDisplay: Story = {
  name: "One display",
  beforeEach: () => {
    backend(twoDisplays.slice(0, 1));
  },
  play: async ({ canvas }) => {
    const map = await canvas.findByRole("group", { name: "Where the panel goes" });
    await expect(within(map).getAllByRole("radio")).toHaveLength(1);
    await expect(canvas.getByRole("radio", { name: MAIN })).toBeChecked();
  },
};

export const ThreeDisplays: Story = {
  name: "Three displays",
  beforeEach: () => {
    backend(threeDisplays, { monitor: DISPLAY2, fullScreen: true });
  },
  play: async ({ canvas, canvasElement }) => {
    await expect(await canvas.findByRole("radio", { name: "DISPLAY2, 1920 × 480" })).toBeChecked();
    await expect(canvas.getByRole("radio", { name: "Full screen" })).toBeChecked();
    await expect(canvas.getByText("Full screen on DISPLAY2")).toBeVisible();
    // The panel is as wide and low as the touch screen it fills.
    await waitFor(() => expect(canvasElement.querySelector(".panel-miniature .panel")).not.toBeNull());
    const small = canvasElement.querySelector(".panel-miniature")!.getBoundingClientRect();
    await expect(Math.abs(small.width / small.height - 4)).toBeLessThan(0.05);
  },
};

/** Plinth on a touch screen under the main monitor, as most use it: the picture of `docs/using-plinth.md`. */
export const WithATouchScreen: Story = {
  tags: ["!dev", "!autodocs"],
  beforeEach: async () => {
    const main = { id: DISPLAY1, name: "Main monitor", x: 0, y: 0, width: 2560, height: 1440, scale: 1, primary: true };
    const second = { ...main, id: "\\\\.\\DISPLAY6", name: "Second monitor", x: 2560, y: 360, width: 1920, height: 1080, primary: false };
    const touch = { ...second, id: DISPLAY2, name: "Touch screen", x: 320, y: 1440, height: 480 };
    // Keys of 64 pixels, 6 rows of 24 on 1920 × 480, as Rust counts them.
    const saved = { monitor: DISPLAY2, fullScreen: true, keySize: "small" as const, fitRows: 6, fitCols: 24 };
    backend([main, second, touch], saved, undefined, await desktopPanel(), true);
    const answer = mocked(invoke).getMockImplementation()!;
    mocked(invoke).mockImplementation(async (cmd, args) => {
      if (cmd === "language_settings") return { chosen: null, system: "en", offered: LANGUAGES };
      // As Rust does with the window: its picture in the docs is as large as it opens.
      if (cmd === "fit_settings_window") {
        const { width, height } = args as { width: number; height: number };
        Object.assign(document.querySelector<HTMLElement>("main.settings-window")!.parentElement!.style, { width: `${width}px`, height: `${height}px` });
        return null;
      }
      // The built-in templates are whole in the ten.
      if (cmd === "template_checks") return { contrast: [], languages: LANGUAGES.map(({ tag }) => ({ tag, missing: 0 })), widgets: [] };
      return answer(cmd, args);
    });
  },
  play: async (context) => {
    // As it is on Windows, with its menu.
    await expect(await context.canvas.findByRole("navigation", { name: "Sections" })).toBeVisible();
    await playWithATouchScreen(context);
  },
};

export const ChoosingADisplayCallsSet: Story = {
  tags: ["!dev", "!autodocs"],
  play: async ({ canvas, userEvent }) => {
    await userEvent.click((await canvas.findByRole("radio", { name: SECOND })).closest("label")!);
    await waitFor(() =>
      expect(lastCall("set_display_settings")).toEqual({ monitor: DISPLAY2, fullScreen: false }),
    );
    await waitFor(() => expect(canvas.getByRole("radio", { name: SECOND })).toBeChecked());

    await userEvent.click(canvas.getByRole("radio", { name: "Full screen" }));
    await waitFor(() =>
      expect(lastCall("set_display_settings")).toEqual({ monitor: DISPLAY2, fullScreen: true }),
    );
    await waitFor(() => expect(canvas.getByRole("radio", { name: "Full screen" })).toBeChecked());

    // Another display keeps the full screen.
    await userEvent.click(canvas.getByRole("radio", { name: MAIN }).closest("label")!);
    await waitFor(() =>
      expect(lastCall("set_display_settings")).toEqual({ monitor: DISPLAY1, fullScreen: true }),
    );
    await waitFor(() => expect(canvas.getByRole("radio", { name: MAIN })).toBeChecked());

    // The window on the main display is saved as no display: it follows the main one.
    await userEvent.click(canvas.getByRole("radio", { name: "Window" }));
    await waitFor(() => expect(lastCall("set_display_settings")).toEqual({ monitor: null, fullScreen: false }));
    await waitFor(() => expect(canvas.getByRole("radio", { name: "Window" })).toBeChecked());
    await expect(canvas.getByRole("radio", { name: MAIN })).toBeChecked();
  },
};

export const AnUnnamedDisplayIsDisabled: Story = {
  tags: ["!dev", "!autodocs"],
  beforeEach: () => {
    backend(
      [...twoDisplays, { id: null, name: "Display 3", x: 4480, y: 0, width: 800, height: 600, scale: 1, primary: false }],
      { monitor: DISPLAY1, fullScreen: true },
    );
  },
  play: async ({ canvas }) => {
    await expect(await canvas.findByRole("radio", { name: "Display 3, 800 × 600" })).toBeDisabled();
    await expect(canvas.getByRole("radio", { name: SECOND })).toBeEnabled();
    // The saved choice is shown as it is.
    await expect(canvas.getByRole("radio", { name: MAIN })).toBeChecked();
    await expect(canvas.getByRole("radio", { name: "Full screen" })).toBeChecked();
  },
};

export const ShowsTheError: Story = {
  name: "Error",
  beforeEach: () => {
    backend(twoDisplays, {}, "`big` does not fit this display: too wide");
  },
  play: async ({ canvas, userEvent }) => {
    await userEvent.click(await canvas.findByRole("radio", { name: SECOND }));
    await expect(await canvas.findByRole("alert")).toHaveTextContent("big does not fit this display: too wide");
    // Nothing changed: the saved choice is still the one shown.
    await expect(canvas.getByRole("radio", { name: MAIN })).toBeChecked();
  },
};

export const ASavedDisplayThatIsNotConnected: Story = {
  name: "Missing display",
  beforeEach: () => {
    backend(twoDisplays, { monitor: "\\\\.\\DISPLAY6", fullScreen: true });
  },
  play: async ({ canvas }) => {
    // The saved display is kept, shown as such, and cannot be chosen again.
    const saved = await canvas.findByRole("radio", { name: "DISPLAY6 · not connected" });
    await expect(saved).toBeChecked();
    await expect(saved).toBeDisabled();
    await expect(canvas.getByText("The panel is a window on the main display until it is back.")).toBeVisible();
    await expect(canvas.getByText("Window on DISPLAY1")).toBeVisible();
    // It has no place in the map, so it is under it.
    const map = canvas.getByRole("radio", { name: SECOND }).closest("label")!;
    await expect(saved.closest("label")!.getBoundingClientRect().top).toBeGreaterThanOrEqual(
      map.getBoundingClientRect().bottom,
    );
    await expect(canvas.getByRole("radio", { name: MAIN })).not.toBeChecked();
    await expect(canvas.getByRole("radio", { name: SECOND })).not.toBeChecked();
    // Full screen does not apply while that display is missing.
    await expect(canvas.getByRole("radio", { name: "Full screen" })).toBeDisabled();
    await expect(canvas.getByRole("radio", { name: "Window" })).toBeEnabled();
  },
};

export const AnotherDisplayInsteadOfTheMissingOne: Story = {
  tags: ["!dev", "!autodocs"],
  beforeEach: () => {
    backend(twoDisplays, { monitor: "\\\\.\\DISPLAY6", fullScreen: true });
  },
  play: async ({ canvas, userEvent }) => {
    await userEvent.click((await canvas.findByRole("radio", { name: SECOND })).closest("label")!);
    // As a window: it was full screen on the other one.
    await waitFor(() =>
      expect(lastCall("set_display_settings")).toEqual({ monitor: DISPLAY2, fullScreen: false }),
    );
    await waitFor(() => expect(canvas.queryByText(/not connected/)).toBeNull());
    await expect(canvas.getByText("Window on DISPLAY2")).toBeVisible();
  },
};

export const ADisplayNoTemplateFits: Story = {
  name: "No template fits",
  beforeEach: () => {
    backend(twoDisplays, {
      monitor: DISPLAY2,
      fullScreen: true,
      placed: { monitor: DISPLAY1, fullScreen: false },
    });
  },
  play: async ({ canvas }) => {
    await expect(
      await canvas.findByText("No template fits DISPLAY2. The panel is a window on the main display."),
    ).toBeVisible();
    await expect(canvas.getByText("Window on DISPLAY1")).toBeVisible();
    // The choice is kept, and can be changed.
    await expect(canvas.getByRole("radio", { name: SECOND })).toBeChecked();
    await expect(canvas.getByRole("radio", { name: "Full screen" })).toBeChecked();
    await expect(canvas.getByRole("radio", { name: "Full screen" })).toBeEnabled();
  },
};

export const ThePanelIsOnThisPcByDefault: Story = {
  tags: ["!dev", "!autodocs"],
  play: async ({ canvas, userEvent }) => {
    const box = await canvas.findByRole("checkbox", { name: "Show the panel on this PC" });
    await expect(box).toBeChecked();
    await expect(box).toBeEnabled();

    await userEvent.click(box);
    await waitFor(() => expect(lastCall("set_panel_on_screen")).toEqual({ on: false }));
    await waitFor(() => expect(box).not.toBeChecked());
    // What is chosen for the panel is still there for when it is back.
    await expect(canvas.getByRole("checkbox", { name: "Keep the mouse off the panel" })).toBeChecked();
    await expect(canvas.getByRole("radio", { name: "Right" })).toBeEnabled();

    await userEvent.click(box);
    await waitFor(() => expect(lastCall("set_panel_on_screen")).toEqual({ on: true }));
    await waitFor(() => expect(box).toBeChecked());
  },
};

export const TheMouseIsKeptOffByDefault: Story = {
  tags: ["!dev", "!autodocs"],
  play: async ({ canvas, userEvent }) => {
    const box = await canvas.findByRole("checkbox", { name: "Keep the mouse off the panel" });
    await expect(box).toBeChecked();
    // It only acts on a full-screen panel, so it can be changed without one.
    await expect(box).toBeEnabled();
    await expect(box).toHaveAccessibleDescription(
      "Only while the panel is full screen, on a display that is not the main one",
    );

    await userEvent.click(box);
    await waitFor(() => expect(lastCall("set_keep_mouse_off")).toEqual({ on: false }));
    await waitFor(() => expect(box).not.toBeChecked());
  },
};

export const TheWindowsAreKeptOffByDefault: Story = {
  tags: ["!dev", "!autodocs"],
  play: async ({ canvas, userEvent }) => {
    const box = await canvas.findByRole("checkbox", { name: "Keep windows off the panel" });
    await expect(box).toBeChecked();
    // As that of the mouse, it can be changed without a full-screen panel.
    await expect(box).toBeEnabled();
    await expect(box).toHaveAccessibleDescription(/full screen/);

    await userEvent.click(box);
    await waitFor(() => expect(lastCall("set_keep_windows_off")).toEqual({ on: false }));
    await waitFor(() => expect(box).not.toBeChecked());
    await expect(canvas.getByRole("checkbox", { name: "Keep the mouse off the panel" })).toBeChecked();
  },
};

export const TheMouseButtonOfThePanelUnchecksTheBox: Story = {
  tags: ["!dev", "!autodocs"],
  play: async ({ canvas }) => {
    const box = await canvas.findByRole("checkbox", { name: "Keep the mouse off the panel" });
    await expect(box).toBeChecked();
    await waitFor(() => expect(handlers["settings-changed"]).toBeDefined());

    fromThePanel({ keepMouseOff: false });

    await waitFor(() => expect(box).not.toBeChecked());
  },
};

export const ChoosingASidebarSideCallsSet: Story = {
  tags: ["!dev", "!autodocs"],
  play: async ({ canvas, userEvent }) => {
    await expect(await canvas.findByRole("group", { name: "Sidebar side" })).toBeVisible();
    await expect(canvas.getByRole("radio", { name: "Right" })).toBeChecked();
    await expect(canvas.getByRole("radio", { name: "Left" })).not.toBeChecked();

    await userEvent.click(canvas.getByRole("radio", { name: "Left" }));
    await waitFor(() => expect(lastCall("set_sidebar_side")).toEqual({ side: "left" }));
    await waitFor(() => expect(canvas.getByRole("radio", { name: "Left" })).toBeChecked());
    await expect(canvas.getByRole("radio", { name: "Right" })).not.toBeChecked();
  },
};

export const ChoosingAKeySizeCallsSet: Story = {
  tags: ["!dev", "!autodocs"],
  play: async ({ canvas, userEvent }) => {
    await expect(await canvas.findByRole("group", { name: "Key size" })).toBeVisible();
    // The key size only counts with `Fixed keys`.
    await userEvent.click(canvas.getByRole("radio", { name: "Fixed keys" }));
    await waitFor(() => expect(canvas.getByRole("radio", { name: "Large" })).toBeEnabled());
    await expect(canvas.getByRole("radio", { name: "Small" })).not.toBeChecked();
    await expect(canvas.getByRole("radio", { name: "Medium" })).toBeChecked();
    await expect(canvas.getByRole("radio", { name: "Large" })).not.toBeChecked();

    await userEvent.click(canvas.getByRole("radio", { name: "Large" }));
    await waitFor(() => expect(lastCall("set_key_size")).toEqual({ keySize: "large" }));
    await waitFor(() => expect(canvas.getByRole("radio", { name: "Large" })).toBeChecked());
    await expect(canvas.getByRole("radio", { name: "Medium" })).not.toBeChecked();
    // The display stays as it was.
    await expect(canvas.getByRole("radio", { name: MAIN })).toBeChecked();
  },
};

/** What the settings say under `Key size` with `Fill screen`. */
const ONLY_FOR_FIXED_KEYS = "Only for Fixed keys: Fill screen sizes keys itself";

export const WithFillScreenTheKeySizeDoesNotCount: Story = {
  name: "Greyed key size",
  play: async ({ canvas, userEvent }) => {
    const group = await canvas.findByRole("group", { name: "Key size" });
    const size = (name: string) => within(group).getByRole("radio", { name });
    // Greyed out, with the chosen one checked, and the line that says why.
    for (const name of ["Small", "Medium", "Large"]) await expect(size(name)).toBeDisabled();
    await expect(size("Medium")).toBeChecked();
    await expect(size("Small")).not.toBeChecked();
    await expect(size("Large")).not.toBeChecked();
    await expect(within(group).getByText(ONLY_FOR_FIXED_KEYS)).toBeVisible();
    await expect(group).toHaveAccessibleDescription(
      `${ONLY_FOR_FIXED_KEYS} Your panel fits up to 4 rows × 10 keys`,
    );

    // A press on one sends nothing.
    await userEvent.click(size("Large").closest("label")!);
    await userEvent.click(size("Small").closest("label")!);
    await expect(invoke).not.toHaveBeenCalledWith("set_key_size", expect.anything());
    await expect(size("Medium")).toBeChecked();

    // With `Fixed keys` they can be picked, and the choice is still the same.
    await userEvent.click(canvas.getByRole("radio", { name: "Fixed keys" }));
    await waitFor(() => expect(size("Medium")).toBeEnabled());
    await expect(size("Small")).toBeEnabled();
    await expect(size("Large")).toBeEnabled();
    await expect(size("Medium")).toBeChecked();
    await expect(within(group).queryByText(ONLY_FOR_FIXED_KEYS)).toBeNull();
    await expect(group).toHaveAccessibleDescription("The size of every key Your panel fits up to 3 rows × 8 keys");
    await expect(invoke).not.toHaveBeenCalledWith("set_key_size", expect.anything());

    // And back: this is the state `axe` looks at.
    await userEvent.click(canvas.getByRole("radio", { name: "Fill screen" }));
    await waitFor(() => expect(size("Medium")).toBeDisabled());
    await expect(size("Medium")).toBeChecked();
  },
};

/** The choices of `Key size`, each with whether it is checked and whether it can be picked, and its lines. */
type KeySizeShown = { small: string; medium: string; large: string; line: string; fits: string };

/** Until `Key size` is as `shown`: each choice `checked` or not, and `greyed` or not. */
async function expectKeySize(canvas: Pick<ReturnType<typeof within>, "findByRole">, shown: KeySizeShown) {
  const group = await canvas.findByRole("group", { name: "Key size" });
  const state = (name: string) => {
    const input = within(group).getByRole<HTMLInputElement>("radio", { name });
    return [input.checked && "checked", input.disabled && "greyed"].filter(Boolean).join(" ");
  };
  await waitFor(() =>
    expect({ small: state("Small"), medium: state("Medium"), large: state("Large") }).toEqual({
      small: shown.small,
      medium: shown.medium,
      large: shown.large,
    }),
  );
  await waitFor(() => expect(group).toHaveAccessibleDescription(`${shown.line} Your panel fits up to ${shown.fits}`));
  await expect(within(group).getByText(shown.line, { exact: true })).toBeVisible();
  // It explains, it does not warn.
  await expect(within(group).queryByRole("alert")).toBeNull();
}

/** The key sizes the view sent, in order. */
const sizesSent = () =>
  mocked(invoke)
    .mock.calls.filter(([cmd]) => cmd === "set_key_size")
    .map(([, args]) => args);

const FITS_SMALL = "4 rows × 10 keys";
const FITS_MEDIUM = "3 rows × 8 keys";
const FITS_LARGE = "2 rows × 7 keys";

export const EveryKeySizeFits: Story = {
  tags: ["!dev", "!autodocs"],
  beforeEach: () => {
    backend(twoDisplays, { layout: "fixed", keySize: "medium" });
  },
  play: async ({ canvas }) => {
    const line = "The size of every key";
    await expectKeySize(canvas, { small: "", medium: "checked", large: "", line, fits: FITS_MEDIUM });
  },
};

export const EveryKeySizeFitsWithLarge: Story = {
  tags: ["!dev", "!autodocs"],
  beforeEach: () => {
    backend(twoDisplays, { layout: "fixed", keySize: "large" });
  },
  play: async ({ canvas }) => {
    const line = "The size of every key";
    await expectKeySize(canvas, { small: "", medium: "", large: "checked", line, fits: FITS_LARGE });
  },
};

export const LargeIsTooBig: Story = {
  name: "Large too big",
  beforeEach: () => {
    backend(twoDisplays, { layout: "fixed", keySize: "large", keysThatFit: ["small", "medium"] });
  },
  play: async ({ canvas }) => {
    const line = "Large is too big here. It returns where it fits";
    await expectKeySize(canvas, { small: "", medium: "checked", large: "greyed", line, fits: FITS_MEDIUM });
  },
};

export const LargeIsTooBigWithMedium: Story = {
  tags: ["!dev", "!autodocs"],
  beforeEach: () => {
    backend(twoDisplays, { layout: "fixed", keySize: "medium", keysThatFit: ["small", "medium"] });
  },
  play: async ({ canvas }) => {
    const line = "Large is too big here";
    await expectKeySize(canvas, { small: "", medium: "checked", large: "greyed", line, fits: FITS_MEDIUM });
  },
};

export const OnlySmallFits: Story = {
  name: "Only Small fits",
  beforeEach: () => {
    backend(twoDisplays, { layout: "fixed", keySize: "large", keysThatFit: ["small"] });
  },
  play: async ({ canvas, userEvent }) => {
    const shown = {
      small: "checked",
      medium: "greyed",
      large: "greyed",
      line: "Only Small fits here. Large returns where it fits",
      fits: FITS_SMALL,
    };
    await expectKeySize(canvas, shown);

    // A press on one that does not fit sends nothing.
    await userEvent.click(canvas.getByRole("radio", { name: "Medium" }).closest("label")!);
    await userEvent.click(canvas.getByRole("radio", { name: "Large" }).closest("label")!);
    await expect(sizesSent()).toEqual([]);
    await expectKeySize(canvas, shown);
  },
};

export const OnlySmallFitsWithMedium: Story = {
  tags: ["!dev", "!autodocs"],
  beforeEach: () => {
    backend(twoDisplays, { layout: "fixed", keySize: "medium", keysThatFit: ["small"] });
  },
  play: async ({ canvas }) => {
    const line = "Only Small fits here. Medium returns where it fits";
    await expectKeySize(canvas, { small: "checked", medium: "greyed", large: "greyed", line, fits: FITS_SMALL });
  },
};

export const TheKeySizeInUseBecomesTheChosenOne: Story = {
  tags: ["!dev", "!autodocs"],
  beforeEach: () => {
    backend(twoDisplays, { layout: "fixed", keySize: "large", keysThatFit: ["small"] });
  },
  play: async ({ canvas, userEvent }) => {
    const small = await canvas.findByRole("radio", { name: "Small" });
    await expect(small).toBeChecked();
    await userEvent.click(small.closest("label")!);

    // The other one is forgotten, and the line no longer names it.
    const line = "Only Small fits here";
    await expectKeySize(canvas, { small: "checked", medium: "greyed", large: "greyed", line, fits: FITS_SMALL });
    await expect(sizesSent()).toEqual([{ keySize: "small" }]);

    // Pressed once more, there is nothing to change.
    await userEvent.click(small.closest("label")!);
    await expect(sizesSent()).toEqual([{ keySize: "small" }]);
  },
};

export const TheKeySizeInUseWithTheSpaceBar: Story = {
  tags: ["!dev", "!autodocs"],
  beforeEach: () => {
    backend(twoDisplays, { layout: "fixed", keySize: "large", keysThatFit: ["small", "medium"] });
  },
  play: async ({ canvas, userEvent }) => {
    const medium = await canvas.findByRole("radio", { name: "Medium" });
    await expect(medium).toBeChecked();
    medium.focus();
    await userEvent.keyboard(" ");

    const line = "Large is too big here";
    await expectKeySize(canvas, { small: "", medium: "checked", large: "greyed", line, fits: FITS_MEDIUM });
    await expect(sizesSent()).toEqual([{ keySize: "medium" }]);
    await expect(medium).toHaveFocus();
  },
};

export const TheTemplateSetsItsKeys: Story = {
  name: "Template sets keys",
  beforeEach: () => {
    backend(twoDisplays, { layout: "fixed", keySize: "medium", templateSetsKeys: true });
  },
  play: async ({ canvas, userEvent }) => {
    const line = "This template sets its own key size";
    const shown = { small: "greyed", medium: "checked greyed", large: "greyed", line, fits: FITS_MEDIUM };
    await expectKeySize(canvas, shown);

    for (const name of ["Small", "Medium", "Large"]) {
      await userEvent.click(canvas.getByRole("radio", { name }).closest("label")!);
    }
    await expect(sizesSent()).toEqual([]);
    await expectKeySize(canvas, shown);
  },
};

export const TheTemplateSetsItsKeysWithLarge: Story = {
  tags: ["!dev", "!autodocs"],
  beforeEach: () => {
    backend(twoDisplays, { layout: "fixed", keySize: "large", templateSetsKeys: true });
  },
  play: async ({ canvas }) => {
    const line = "This template sets its own key size";
    await expectKeySize(canvas, { small: "greyed", medium: "greyed", large: "checked greyed", line, fits: FITS_LARGE });
  },
};

export const ARefusedDisplayShowsWhy: Story = {
  tags: ["!dev", "!autodocs"],
  beforeEach: () => {
    backend(twoDisplays, {}, "`tall` does not fit this display: page grid height needs 328px");
  },
  play: async ({ canvas, userEvent }) => {
    await userEvent.click(await canvas.findByRole("radio", { name: "Full screen" }));
    await expect(await canvas.findByRole("alert")).toHaveTextContent(
      "tall does not fit this display: page grid height needs 328px",
    );
    // What is saved is still what is shown.
    await expect(canvas.getByRole("radio", { name: "Window" })).toBeChecked();
    await expect(canvas.getByRole("radio", { name: "Full screen" })).not.toBeChecked();
    await expect(canvas.getByText("Window on DISPLAY1")).toBeVisible();
  },
};

export const ChoosingALayoutCallsSet: Story = {
  tags: ["!dev", "!autodocs"],
  play: async ({ canvas, userEvent }) => {
    await expect(await canvas.findByRole("group", { name: "Layout" })).toBeVisible();
    await expect(canvas.getByRole("radio", { name: "Fill screen" })).toBeChecked();
    await expect(canvas.getByRole("radio", { name: "Fixed keys" })).not.toBeChecked();
    // What the key size means in the layout on screen.
    await expect(canvas.getByText(ONLY_FOR_FIXED_KEYS)).toBeVisible();

    await userEvent.click(canvas.getByRole("radio", { name: "Fixed keys" }));
    await waitFor(() => expect(lastCall("set_layout")).toEqual({ layout: "fixed" }));
    await waitFor(() => expect(canvas.getByRole("radio", { name: "Fixed keys" })).toBeChecked());
    await expect(canvas.getByRole("radio", { name: "Fill screen" })).not.toBeChecked();
    await expect(canvas.getByText("The size of every key")).toBeVisible();
    await expect(canvas.queryByText(ONLY_FOR_FIXED_KEYS)).toBeNull();
    // The key size stays as it was.
    await expect(canvas.getByRole("radio", { name: "Medium" })).toBeChecked();
  },
};

export const AnimationsAlwaysAnimateByDefault: Story = {
  tags: ["!dev", "!autodocs"],
  play: async ({ canvas }) => {
    const list = await canvas.findByRole<HTMLSelectElement>("combobox", { name: "Animations" });
    await expect(list).toBeVisible();
    await expect([...list.options].map(({ text }) => text)).toEqual(["Always animate", "Follow Windows", "Reduce motion"]);
    await expect(list).toHaveDisplayValue("Always animate");
    // What the chosen one does is a line under the name, for everybody.
    const hint = canvas.getByText("Slides and zooms even when Windows asks for less motion");
    await expect(hint).toBeVisible();
    await expect(hint.getBoundingClientRect().width).toBeGreaterThan(20);
    await expect(list).toHaveAccessibleDescription("Slides and zooms even when Windows asks for less motion");
  },
};

export const AnimationsFollowWindows: Story = {
  tags: ["!dev", "!autodocs"],
  play: async ({ canvas, userEvent }) => {
    const list = await canvas.findByRole("combobox", { name: "Animations" });
    await userEvent.selectOptions(list, "Follow Windows");
    await waitFor(() => expect(lastCall("set_motion")).toEqual({ motion: "system" }));
    await waitFor(() => expect(list).toHaveDisplayValue("Follow Windows"));
    await expect(list).toHaveAccessibleDescription("Slides and zooms unless Windows asks for less motion");
    // The layout stays as it was.
    await expect(canvas.getByRole("radio", { name: "Fill screen" })).toBeChecked();
  },
};

export const AnimationsReduceMotion: Story = {
  tags: ["!dev", "!autodocs"],
  beforeEach: () => {
    backend(twoDisplays, { motion: "reduced" });
  },
  play: async ({ canvas }) => {
    // The saved choice is the one shown.
    const list = await canvas.findByRole("combobox", { name: "Animations" });
    await expect(list).toHaveDisplayValue("Reduce motion");
    await expect(list).toHaveAccessibleDescription("Fades instead of sliding or zooming");
  },
};

/** What the panel says of the moving pictures, whatever is chosen: their name, the three choices, and what the chosen one does. */
export const TheMovingPictures: Story = {
  name: "The moving pictures",
  play: async ({ canvas, canvasElement, userEvent }) => {
    const list = await canvas.findByRole<HTMLSelectElement>("combobox", { name: "Moving pictures" });
    await expect(list).toBeVisible();
    await expect([...list.options].map(({ text }) => text)).toEqual(["Quality", "Balanced", "Performance"]);
    await expect(list).toHaveDisplayValue("Quality");
    const animations = canvas.getByRole("combobox", { name: "Animations" });
    await expect(list.getBoundingClientRect().top).toBeGreaterThan(animations.getBoundingClientRect().bottom);
    // Nothing scrolls, whatever is chosen.
    const column = canvasElement.querySelector(".settings-window__options")!;
    for (const [name, movingPictures, does] of [
      ["Balanced", "balanced", "10 pictures a second, where it can be done"],
      ["Performance", "performance", "They stand still"],
      ["Quality", "quality", "As they are drawn"],
    ]) {
      await userEvent.selectOptions(list, name);
      await waitFor(() => expect(lastCall("set_moving_pictures")).toEqual({ movingPictures }));
      await waitFor(() => expect(list).toHaveDisplayValue(name));
      await expect(await canvas.findByText(does, { exact: false })).toBeVisible();
      await expect(column.scrollHeight).toBe(column.clientHeight);
    }
    // How the pages move is another choice.
    await expect(animations).toHaveDisplayValue("Always animate");
  },
};

export const ALongRefusalIsReadWithoutScrolling: Story = {
  tags: ["!dev", "!autodocs"],
  beforeEach: () => {
    // As long as the ones Windows shows.
    backend(
      twoDisplays,
      {},
      "`full/` does not fit this display: its buttons need 800 pixels of width, and there are 772 next to the sidebar",
    );
  },
  play: async ({ canvas, canvasElement, userEvent }) => {
    await userEvent.click(await canvas.findByRole("radio", { name: SECOND }));
    const alert = await canvas.findByRole("alert");
    await expect(alert).toHaveTextContent("there are 772 next to the sidebar");
    // The whole message is at the foot of the window, right across it, under both columns.
    const boxOf = (selector: string) => canvasElement.querySelector(selector)!.getBoundingClientRect();
    const inside = boxOf("main.settings-window");
    const message = alert.getBoundingClientRect();
    await expect(message.bottom).toBeLessThanOrEqual(inside.bottom);
    await expect(alert.scrollHeight).toBeLessThanOrEqual(alert.clientHeight);
    for (const column of [boxOf(".settings-window__map"), boxOf(".settings-window__options")]) {
      await expect(message.top).toBeGreaterThanOrEqual(column.bottom);
      await expect(message.left).toBeLessThan(column.left + column.width / 2);
      await expect(message.right).toBeGreaterThan(column.left + column.width / 2);
    }
    // The choices are still there to pick another display.
    await expect(canvas.getByRole("radio", { name: MAIN })).toBeChecked();
  },
};

export const PickingTheCheckedChoiceDismissesTheRefusal: Story = {
  tags: ["!dev", "!autodocs"],
  beforeEach: () => {
    backend(twoDisplays, {}, "`full/` does not fit this display: page grid height needs 328px");
  },
  play: async ({ canvas, userEvent }) => {
    await userEvent.click(await canvas.findByRole("radio", { name: SECOND }));
    await expect(await canvas.findByRole("alert")).toBeVisible();
    const sent = () => mocked(invoke).mock.calls.filter(([cmd]) => cmd === "set_display_settings");
    await expect(sent()).toHaveLength(1);
    // Keeping the saved display is an answer to the refusal: the message goes,
    // and nothing is sent, since nothing changes.
    await userEvent.click(canvas.getByRole("radio", { name: MAIN }));
    await waitFor(() => expect(canvas.queryByRole("alert")).toBeNull());
    await expect(sent()).toHaveLength(1);
    await expect(canvas.getByRole("radio", { name: MAIN })).toBeChecked();
  },
};

export const WithContrastProblems: Story = {
  name: "Contrast warning",
  beforeEach: () => {
    checks = [
      {
        component: "danger_key",
        tone: "danger",
        foreground: "color.button.text.rest",
        background: "color.button.background.rest",
        ratio: 2.08,
        required: 4.5,
      },
      {
        component: "danger_key",
        tone: "danger",
        foreground: "color.button.border",
        background: "color.panel.background",
        ratio: 2.5,
        required: 3,
      },
    ];
  },
  play: async ({ canvas }) => {
    const check = await canvas.findByRole("region", { name: "Template check" });
    const lines = await within(check).findAllByRole("listitem");
    await expect(lines.map((line) => line.textContent)).toEqual([
      "danger_key · color.button.text.rest on color.button.background.rest · 2.0:1 (needs 4.5:1)",
      "danger_key · color.button.border on color.panel.background · 2.5:1 (needs 3:1)",
    ]);
    await expect(within(check).queryByText("No contrast problems")).toBeNull();
    // A warning, not a refusal.
    await expect(canvas.queryByRole("alert")).toBeNull();
  },
};

export const WithAWidgetWrittenBadly: Story = {
  name: "Widget warnings",
  beforeEach: () => {
    widgetChecks = [
      { widget: "performance-meter", kind: "unknownPart", look: "radar", part: "sinal" },
      { widget: "performance-meter", kind: "outOfRange", at: "radar.turn" },
      { widget: "performance-meter", kind: "imageNotRead", at: "radar.glass" },
      { widget: "performance-meter", kind: "crossed", at: "cpu_warn" },
      { widget: "performance-meter", kind: "contrast", look: "gauge", part: "fill", level: "warn", ratio: 1.4, required: 3 },
      { widget: "my-clock", kind: "missing", button: "time" },
    ];
  },
  play: async ({ canvas }) => {
    const check = await canvas.findByRole("region", { name: "Template check" });
    const lines = await within(check).findAllByRole("listitem");
    const said = ["sinal", "radar.turn", "radar.glass", "cpu_warn", "fill", "time"];
    await expect(lines).toHaveLength(said.length);
    for (const [i, name] of said.entries()) await expect(lines[i]).toHaveTextContent(name);
    await expect(lines[0]).toHaveTextContent("performance-meter");
    await expect(lines[5]).toHaveTextContent("my-clock");
    // A warning, not a refusal: the template is used as it is.
    await expect(canvas.queryByRole("alert")).toBeNull();
  },
};

export const WithoutContrastProblems: Story = {
  tags: ["!dev", "!autodocs"],
  play: async ({ canvas }) => {
    const check = await canvas.findByRole("region", { name: "Template check" });
    await expect(await within(check).findByText("No contrast problems")).toBeVisible();
    await expect(within(check).queryAllByRole("listitem")).toHaveLength(0);
  },
};

export const InSpanish: Story = {
  name: "In Spanish",
  parameters: { language: "es" },
  beforeEach: () => {
    backend(threeDisplays, { layout: "fixed" }, undefined, undefined, true);
    checks = [
      {
        component: "danger_key",
        tone: "danger",
        foreground: "color.button.text.rest",
        background: "color.button.background.rest",
        ratio: 2.08,
        required: 4.5,
      },
    ];
  },
  play: async ({ canvas }) => {
    const map = await canvas.findByRole("group", { name: "Dónde va el panel" });
    await expect(within(map).getByRole("radio", { name: "DISPLAY1, 5120 × 1440, pantalla principal" })).toBeChecked();
    await expect(within(map).getByText("DISPLAY1 · principal")).toBeVisible();
    await expect(canvas.getByText("Ventana en DISPLAY1")).toBeVisible();
    await expect(await canvas.findByRole("combobox", { name: "Plantilla" })).toBeVisible();
    const menu = within(await canvas.findByRole("navigation", { name: "Secciones" }));
    // The templates have their section between the panel and the buttons now.
    await expect(menu.getAllByRole("button").map((entry) => entry.textContent)).toEqual(["Panel", "Plantillas", "Botones", "Aplicaciones", "Plugins"]);

    // Each setting with its choices, in the order of the window.
    const groups = canvas.getAllByRole("group").filter((group) => group !== map && group.closest("select") === null);
    await expect(
      groups.map((group) => [
        group.querySelector("legend")?.textContent,
        ...within(group).getAllByRole("radio").map((choice) => choice.closest("label")?.textContent),
      ]),
    ).toEqual([
      ["Mostrar como", "Pantalla completa", "Ventana"],
      ["Lado de la barra lateral", "Izquierda", "Derecha"],
      ["Distribución", "Llenar pantalla", "Teclas fijas"],
      ["Tamaño de tecla", "Pequeño", "Mediano", "Grande"],
    ]);
    const animations = canvas.getByRole<HTMLSelectElement>("combobox", { name: "Animaciones" });
    await expect([...animations.options].map(({ text }) => text)).toEqual(["Siempre", "Según Windows", "Reducir movimiento"]);
    const pictures = canvas.getByRole<HTMLSelectElement>("combobox", { name: "Dibujos en movimiento" });
    await expect([...pictures.options].map(({ text }) => text)).toEqual(["Calidad", "Equilibrado", "Rendimiento"]);
    await expect(canvas.getByRole("checkbox", { name: "Mostrar el panel en este PC" })).toBeChecked();
    const mouse = canvas.getByRole("checkbox", { name: "Mantener el ratón fuera del panel" });
    await expect(mouse).toHaveAccessibleDescription(
      "Solo con el panel a pantalla completa, en una pantalla que no sea la principal",
    );
    const windows = canvas.getByRole("checkbox", { name: "Mantener las ventanas fuera del panel" });
    await expect(windows).toBeChecked();
    await expect(windows).toHaveAccessibleDescription(/pantalla completa/);
    await expect(canvas.getByRole("group", { name: "Tamaño de tecla" })).toHaveAccessibleDescription(
      "El tamaño de todas las teclas Máximo: 3 filas × 8 teclas",
    );

    const check = await canvas.findByRole("region", { name: "Revisión de la plantilla" });
    await expect(within(check).getByRole("listitem")).toHaveTextContent(
      "danger_key · color.button.text.rest sobre color.button.background.rest · 2,0:1 (necesita 4,5:1)",
    );
  },
};
