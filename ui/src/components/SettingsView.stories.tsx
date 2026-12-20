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
  SidebarSide,
} from "../adapters/panelApi";
import { SettingsView } from "./SettingsView";

const DISPLAY1 = "\\\\.\\DISPLAY1";
const DISPLAY2 = "\\\\.\\DISPLAY2";

const twoDisplays: Display[] = [
  { id: DISPLAY1, label: "DISPLAY1 · 1920×1080 (primary)", primary: true },
  { id: DISPLAY2, label: "DISPLAY2 · 2560×1440", primary: false },
];

const fourDisplays: Display[] = [
  ...twoDisplays,
  { id: "\\\\.\\DISPLAY3", label: "DISPLAY3 · 1920×1080", primary: false },
  { id: "\\\\.\\DISPLAY4", label: "DISPLAY4 · 5120×1440", primary: false },
];

/**
 * The arguments of the last `cmd` the view sent. The view also asks the
 * window for its height whenever its content changes, so the last command of
 * all is not always the one a story is looking at.
 */
function lastCall(cmd: string): unknown {
  return mocked(invoke).mock.calls.filter(([c]) => c === cmd).at(-1)?.[1];
}

/** The heights the view asked the window for, in order. */
function fitHeights(): number[] {
  return mocked(invoke)
    .mock.calls.filter(([cmd]) => cmd === "fit_settings_window")
    .map(([, args]) => (args as { height: number }).height);
}

/**
 * The content's height as the story draws it: the frame, padding included,
 * which takes its content's height.
 */
function contentHeight(canvasElement: HTMLElement): number {
  return canvasElement.querySelector<HTMLElement>("main.settings")!.getBoundingClientRect().height;
}

/** The settings the backend holds now: the commands change them, and so does `fromThePanel`. */
let settings: DisplaySettings;

/** What `template_checks` answers: the pairs of the active template's colours that fall short. */
let checks: ContrastFailure[] = [];

/** The handler of each event the view listens to, by event name. */
let handlers: Record<string, () => void> = {};

/** A press on the panel changes `patch` of the settings and tells the view so, as Rust does. */
function fromThePanel(patch: Partial<DisplaySettings>) {
  settings = { ...settings, ...patch };
  handlers["settings-changed"]?.();
}

/**
 * The backend as the Tauri commands answer: `set_display_settings`,
 * `set_key_size`, `set_layout`, `set_motion`, `set_keep_mouse_off` and
 * `set_sidebar_side` save what they get and answer with all the settings, or
 * throw `failSet` when it is given; `fit_settings_window` does nothing, and
 * `template_checks` answers `checks`.
 */
function backend(displays: Display[], saved: DisplaySettings, failSet?: string) {
  settings = saved;
  mocked(invoke).mockImplementation(async (cmd: string, args?: unknown) => {
    if (cmd === "list_displays") return displays;
    if (cmd === "display_settings") return settings;
    if (cmd === "set_display_settings") {
      if (failSet !== undefined) throw failSet;
      const { monitor, fullScreen } = args as Pick<DisplaySettings, "monitor" | "fullScreen">;
      settings = { ...settings, monitor, fullScreen };
      return settings;
    }
    if (cmd === "set_key_size") {
      if (failSet !== undefined) throw failSet;
      settings = { ...settings, keySize: (args as { keySize: KeySize }).keySize };
      return settings;
    }
    if (cmd === "set_layout") {
      if (failSet !== undefined) throw failSet;
      settings = { ...settings, layout: (args as { layout: LayoutMode }).layout };
      return settings;
    }
    if (cmd === "fit_settings_window") return undefined;
    if (cmd === "template_checks") return checks;
    if (cmd === "set_motion") {
      if (failSet !== undefined) throw failSet;
      settings = { ...settings, motion: (args as { motion: MotionMode }).motion };
      return settings;
    }
    if (cmd === "set_keep_mouse_off") {
      if (failSet !== undefined) throw failSet;
      settings = { ...settings, keepMouseOff: (args as { on: boolean }).on };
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
  component: SettingsView,
  // Inside the settings window as `SettingsApp` draws it, as tall as its
  // content, which is the height the view asks the window for.
  parameters: { window: "settings" },
  decorators: [
    (Story) => (
      <main className="settings">
        <Story />
      </main>
    ),
  ],
  beforeEach: () => {
    mocked(invoke).mockReset();
    checks = [];
    handlers = {};
    mocked(listen).mockReset();
    mocked(listen).mockImplementation(async (event, handler) => {
      handlers[event] = () => handler({ event, id: 1, payload: null });
      return () => {};
    });
    backend(twoDisplays, { monitor: null, fullScreen: false, keySize: "medium", layout: "fill", motion: "always", keepMouseOff: true, sidebarSide: "right", fitRows: 3, fitCols: 8 });
  },
} satisfies Meta<typeof SettingsView>;

export default meta;
type Story = StoryObj<typeof meta>;

export const TwoDisplays: Story = {
  name: "Two displays",
  play: async ({ canvas, canvasElement }) => {
    const group = await canvas.findByRole("group", { name: "Display" });
    await expect(group).toBeVisible();
    // In the settings window, 480 wide, not in the panel's frame.
    await expect(canvasElement.querySelector(".panel")).toBeNull();
    await expect(canvasElement.querySelector("main.settings")?.getBoundingClientRect().width).toBe(480);
    await expect(canvas.getByRole("radio", { name: "Window on the primary display" })).toBeChecked();
    await expect(canvas.getByRole("radio", { name: "DISPLAY1 · 1920×1080 (primary)" })).not.toBeChecked();
    await expect(canvas.getByRole("radio", { name: "DISPLAY2 · 2560×1440" })).not.toBeChecked();
    // Full screen only means something on a chosen display.
    await expect(canvas.getByRole("checkbox", { name: "Full screen" })).toBeDisabled();
  },
};

export const ChoosingADisplayCallsSet: Story = {
  tags: ["!dev", "!autodocs"],
  play: async ({ canvas, userEvent }) => {
    await userEvent.click(await canvas.findByRole("radio", { name: "DISPLAY2 · 2560×1440" }));
    await waitFor(() =>
      expect(lastCall("set_display_settings")).toEqual({ monitor: DISPLAY2, fullScreen: false }),
    );
    const fullScreen = canvas.getByRole("checkbox", { name: "Full screen" });
    await waitFor(() => expect(fullScreen).toBeEnabled());
    await expect(canvas.getByRole("radio", { name: "DISPLAY2 · 2560×1440" })).toBeChecked();

    await userEvent.click(fullScreen);
    await waitFor(() =>
      expect(lastCall("set_display_settings")).toEqual({ monitor: DISPLAY2, fullScreen: true }),
    );
    await waitFor(() => expect(fullScreen).toBeChecked());
  },
};

export const AnUnnamedDisplayIsDisabled: Story = {
  tags: ["!dev", "!autodocs"],
  beforeEach: () => {
    backend([...twoDisplays, { id: null, label: "Display 3 · 800×600", primary: false }], {
      monitor: DISPLAY1,
      fullScreen: true,
      keySize: "medium",
      layout: "fill",
      motion: "always",
      keepMouseOff: true,
      sidebarSide: "right",
      fitRows: 3,
      fitCols: 8,
    });
  },
  play: async ({ canvas }) => {
    await expect(await canvas.findByRole("radio", { name: "Display 3 · 800×600" })).toBeDisabled();
    await expect(canvas.getByRole("radio", { name: "DISPLAY2 · 2560×1440" })).toBeEnabled();
    // The saved choice is shown as it is.
    await expect(canvas.getByRole("radio", { name: "DISPLAY1 · 1920×1080 (primary)" })).toBeChecked();
    await expect(canvas.getByRole("checkbox", { name: "Full screen" })).toBeChecked();
  },
};

export const ShowsTheError: Story = {
  name: "Error",
  beforeEach: () => {
    backend(twoDisplays, { monitor: null, fullScreen: false, keySize: "medium", layout: "fill", motion: "always", keepMouseOff: true, sidebarSide: "right", fitRows: 3, fitCols: 8 }, "`big` does not fit this display: too wide");
  },
  play: async ({ canvas, userEvent }) => {
    await userEvent.click(await canvas.findByRole("radio", { name: "DISPLAY2 · 2560×1440" }));
    await expect(await canvas.findByRole("alert")).toHaveTextContent("`big` does not fit this display: too wide");
    // Nothing changed: the saved choice is still the one shown.
    await expect(canvas.getByRole("radio", { name: "Window on the primary display" })).toBeChecked();
  },
};

export const ASavedDisplayThatIsNotConnected: Story = {
  name: "Missing display",
  beforeEach: () => {
    backend(twoDisplays, { monitor: "\\\\.\\DISPLAY6", fullScreen: true, keySize: "medium", layout: "fill", motion: "always", keepMouseOff: true, sidebarSide: "right", fitRows: 3, fitCols: 8 });
  },
  play: async ({ canvas }) => {
    // The saved display is kept, shown as such, and cannot be chosen again.
    const saved = await canvas.findByRole("radio", { name: "DISPLAY6 · not connected" });
    await expect(saved).toBeChecked();
    await expect(saved).toBeDisabled();
    await expect(canvas.getByRole("radio", { name: "Window on the primary display" })).not.toBeChecked();
    // Full screen does not apply while that display is missing.
    await expect(canvas.getByRole("checkbox", { name: "Full screen" })).toBeDisabled();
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
    await expect(canvas.getByRole("radio", { name: "Small" })).not.toBeChecked();
    await expect(canvas.getByRole("radio", { name: "Medium" })).toBeChecked();
    await expect(canvas.getByRole("radio", { name: "Large" })).not.toBeChecked();

    await userEvent.click(canvas.getByRole("radio", { name: "Large" }));
    await waitFor(() => expect(lastCall("set_key_size")).toEqual({ keySize: "large" }));
    await waitFor(() => expect(canvas.getByRole("radio", { name: "Large" })).toBeChecked());
    // The display stays as it was.
    await expect(canvas.getByRole("radio", { name: "Window on the primary display" })).toBeChecked();
  },
};

export const ARefusedKeySizeShowsWhy: Story = {
  tags: ["!dev", "!autodocs"],
  beforeEach: () => {
    backend(
      twoDisplays,
      { monitor: null, fullScreen: false, keySize: "medium", layout: "fill", motion: "always", keepMouseOff: true, sidebarSide: "right", fitRows: 3, fitCols: 8 },
      "`tall` does not fit this key size: page grid height needs 328px",
    );
  },
  play: async ({ canvas, userEvent }) => {
    await userEvent.click(await canvas.findByRole("radio", { name: "Large" }));
    await expect(await canvas.findByRole("alert")).toHaveTextContent(
      "`tall` does not fit this key size: page grid height needs 328px",
    );
    // The saved key size is still the one shown.
    await expect(canvas.getByRole("radio", { name: "Medium" })).toBeChecked();
    await expect(canvas.getByRole("radio", { name: "Large" })).not.toBeChecked();
  },
};

export const ChoosingALayoutCallsSet: Story = {
  tags: ["!dev", "!autodocs"],
  play: async ({ canvas, userEvent }) => {
    await expect(await canvas.findByRole("group", { name: "Layout" })).toBeVisible();
    await expect(canvas.getByRole("radio", { name: "Fill screen" })).toBeChecked();
    await expect(canvas.getByRole("radio", { name: "Fixed keys" })).not.toBeChecked();
    // What the key size means in the layout on screen.
    await expect(canvas.getByText("The smallest a key can get")).toBeVisible();

    await userEvent.click(canvas.getByRole("radio", { name: "Fixed keys" }));
    await waitFor(() => expect(lastCall("set_layout")).toEqual({ layout: "fixed" }));
    await waitFor(() => expect(canvas.getByRole("radio", { name: "Fixed keys" })).toBeChecked());
    await expect(canvas.getByRole("radio", { name: "Fill screen" })).not.toBeChecked();
    await expect(canvas.getByText("The size of every key")).toBeVisible();
    await expect(canvas.queryByText("The smallest a key can get")).toBeNull();
    // The key size stays as it was.
    await expect(canvas.getByRole("radio", { name: "Medium" })).toBeChecked();
  },
};

export const AnimationsAlwaysAnimateByDefault: Story = {
  tags: ["!dev", "!autodocs"],
  play: async ({ canvas }) => {
    const group = await canvas.findByRole("group", { name: "Animations" });
    await expect(group).toBeVisible();
    await expect(canvas.getByRole("radio", { name: "Always animate" })).toBeChecked();
    await expect(canvas.getByRole("radio", { name: "Follow Windows" })).not.toBeChecked();
    await expect(canvas.getByRole("radio", { name: "Reduce motion" })).not.toBeChecked();
    // The group is described by what the checked choice does.
    await expect(group).toHaveAccessibleDescription("Slides and zooms even when Windows asks for less motion");
  },
};

export const AnimationsFollowWindows: Story = {
  tags: ["!dev", "!autodocs"],
  play: async ({ canvas, userEvent }) => {
    await userEvent.click(await canvas.findByRole("radio", { name: "Follow Windows" }));
    await waitFor(() => expect(lastCall("set_motion")).toEqual({ motion: "system" }));
    await waitFor(() => expect(canvas.getByRole("radio", { name: "Follow Windows" })).toBeChecked());
    await expect(canvas.getByRole("radio", { name: "Always animate" })).not.toBeChecked();
    await expect(canvas.getByRole("group", { name: "Animations" })).toHaveAccessibleDescription(
      "Slides and zooms unless Windows asks for less motion",
    );
    // The layout stays as it was.
    await expect(canvas.getByRole("radio", { name: "Fill screen" })).toBeChecked();
  },
};

export const AnimationsReduceMotion: Story = {
  tags: ["!dev", "!autodocs"],
  beforeEach: () => {
    backend(twoDisplays, { monitor: null, fullScreen: false, keySize: "medium", layout: "fill", motion: "reduced", keepMouseOff: true, sidebarSide: "right", fitRows: 3, fitCols: 8 });
  },
  play: async ({ canvas }) => {
    // The saved choice is the one shown.
    await expect(await canvas.findByRole("radio", { name: "Reduce motion" })).toBeChecked();
    await expect(canvas.getByRole("radio", { name: "Always animate" })).not.toBeChecked();
    await expect(canvas.getByRole("radio", { name: "Follow Windows" })).not.toBeChecked();
    await expect(canvas.getByRole("group", { name: "Animations" })).toHaveAccessibleDescription(
      "Fades instead of sliding or zooming",
    );
  },
};

export const TheWindowAsksForItsContentHeight: Story = {
  tags: ["!dev", "!autodocs"],
  play: async ({ canvas, canvasElement }) => {
    await expect(await canvas.findByRole("group", { name: "Animations" })).toBeVisible();
    // Two displays, `Full screen`, `Keep the mouse off the panel`, `Layout`,
    // `Sidebar side`, `Key size` and `Animations`, with their hints: the window
    // is asked for exactly their height.
    await waitFor(() => expect(invoke).toHaveBeenCalledWith("fit_settings_window", expect.anything()));
    await waitFor(() => expect(Math.abs(fitHeights().at(-1)! - contentHeight(canvasElement))).toBeLessThanOrEqual(1));
  },
};

export const FourDisplaysAskForMoreHeight: Story = {
  tags: ["!dev", "!autodocs"],
  beforeEach: () => {
    backend(fourDisplays, { monitor: null, fullScreen: false, keySize: "medium", layout: "fill", motion: "always", keepMouseOff: true, sidebarSide: "right", fitRows: 3, fitCols: 8 });
  },
  play: async ({ canvas, canvasElement }) => {
    await expect(await canvas.findByRole("group", { name: "Animations" })).toBeVisible();
    await waitFor(() => expect(invoke).toHaveBeenCalledWith("fit_settings_window", expect.anything()));
    const content = contentHeight(canvasElement);
    await waitFor(() => expect(Math.abs(fitHeights().at(-1)! - content)).toBeLessThanOrEqual(1));
    // Without the last two displays the content would be lower by their
    // lines: the window asks for more than with two.
    const second = canvas.getByRole("radio", { name: "DISPLAY2 · 2560×1440" }).closest("label")!;
    const fourth = canvas.getByRole("radio", { name: "DISPLAY4 · 5120×1440" }).closest("label")!;
    const withTwo = content - (fourth.getBoundingClientRect().bottom - second.getBoundingClientRect().bottom);
    await expect(fitHeights().at(-1)!).toBeGreaterThan(withTwo);
  },
};

export const ALongRefusalIsReadWithoutScrolling: Story = {
  tags: ["!dev", "!autodocs"],
  beforeEach: () => {
    // The refusal as Windows showed it, under a window that is already full.
    backend(
      twoDisplays,
      { monitor: null, fullScreen: false, keySize: "small", layout: "fill", motion: "always", keepMouseOff: true, sidebarSide: "right", fitRows: 3, fitCols: 10 },
      "`full/` does not fit this key size: the theme does not fit the panel: page grid height needs 328px but only 300px are available",
    );
  },
  play: async ({ canvas, canvasElement, userEvent }) => {
    await userEvent.click(await canvas.findByRole("radio", { name: "Large" }));
    const alert = await canvas.findByRole("alert");
    await expect(alert).toHaveTextContent("only 300px are available");
    // The whole message is inside the window as it opens, without scrolling.
    const frame = canvasElement.querySelector<HTMLElement>("main.settings")!;
    await expect(frame.scrollTop).toBe(0);
    const inside = frame.getBoundingClientRect();
    const message = alert.getBoundingClientRect();
    await expect(message.top).toBeGreaterThanOrEqual(inside.top);
    await expect(message.bottom).toBeLessThanOrEqual(inside.bottom);
    // The window is asked for a height that takes the message in.
    await waitFor(() => expect(fitHeights().at(-1)).toBeGreaterThanOrEqual(message.bottom - inside.top));
    // The choices are still there to pick another size.
    await expect(canvas.getByRole("radio", { name: "Small" })).toBeChecked();
  },
};

export const PickingTheCheckedChoiceDismissesTheRefusal: Story = {
  tags: ["!dev", "!autodocs"],
  beforeEach: () => {
    backend(
      twoDisplays,
      { monitor: null, fullScreen: false, keySize: "small", layout: "fill", motion: "always", keepMouseOff: true, sidebarSide: "right", fitRows: 3, fitCols: 10 },
      "`full/` does not fit this key size: page grid height needs 328px",
    );
  },
  play: async ({ canvas, userEvent }) => {
    await userEvent.click(await canvas.findByRole("radio", { name: "Large" }));
    await expect(await canvas.findByRole("alert")).toBeVisible();
    // Keeping the saved size is an answer to the refusal: the message goes,
    // and nothing is sent, since nothing changes.
    await userEvent.click(canvas.getByRole("radio", { name: "Small" }));
    await waitFor(() => expect(canvas.queryByRole("alert")).toBeNull());
    await expect(invoke).not.toHaveBeenCalledWith("set_key_size", { keySize: "small" });
    await expect(canvas.getByRole("radio", { name: "Small" })).toBeChecked();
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
      "danger_key · color.button.text.rest on color.button.background.rest · 2.1:1 (needs 4.5:1)",
      "danger_key · color.button.border on color.panel.background · 2.5:1 (needs 3:1)",
    ]);
    await expect(within(check).queryByText("No contrast problems")).toBeNull();
    // A warning, not a refusal.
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
