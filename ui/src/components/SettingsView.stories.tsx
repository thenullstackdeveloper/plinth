import type { Meta, StoryObj } from "@storybook/react-vite";
import { invoke } from "@tauri-apps/api/core";
import { expect, mocked, waitFor } from "storybook/test";

import type { Display, DisplaySettings } from "../adapters/panelApi";
import { SettingsView } from "./SettingsView";

const DISPLAY1 = "\\\\.\\DISPLAY1";
const DISPLAY2 = "\\\\.\\DISPLAY2";

const twoDisplays: Display[] = [
  { id: DISPLAY1, label: "DISPLAY1 · 1920×1080 (primary)", primary: true },
  { id: DISPLAY2, label: "DISPLAY2 · 2560×1440", primary: false },
];

/** The backend as the Tauri commands answer: `set_display_settings` saves what it gets and answers with it. */
function backend(displays: Display[], saved: DisplaySettings, failSet?: string) {
  let settings = saved;
  mocked(invoke).mockImplementation(async (cmd: string, args?: unknown) => {
    if (cmd === "list_displays") return displays;
    if (cmd === "display_settings") return settings;
    if (cmd === "set_display_settings") {
      if (failSet !== undefined) throw failSet;
      settings = args as DisplaySettings;
      return settings;
    }
    throw new Error(`unexpected command ${cmd}`);
  });
}

const meta = {
  component: SettingsView,
  beforeEach: () => {
    mocked(invoke).mockReset();
    backend(twoDisplays, { monitor: null, fullScreen: false });
  },
} satisfies Meta<typeof SettingsView>;

export default meta;
type Story = StoryObj<typeof meta>;

export const TwoDisplays: Story = {
  play: async ({ canvas }) => {
    const group = await canvas.findByRole("group", { name: "Display" });
    await expect(group).toBeVisible();
    await expect(canvas.getByRole("radio", { name: "Window on the primary display" })).toBeChecked();
    await expect(canvas.getByRole("radio", { name: "DISPLAY1 · 1920×1080 (primary)" })).not.toBeChecked();
    await expect(canvas.getByRole("radio", { name: "DISPLAY2 · 2560×1440" })).not.toBeChecked();
    // Full screen only means something on a chosen display.
    await expect(canvas.getByRole("checkbox", { name: "Full screen" })).toBeDisabled();
  },
};

export const ChoosingADisplayCallsSet: Story = {
  play: async ({ canvas, userEvent }) => {
    await userEvent.click(await canvas.findByRole("radio", { name: "DISPLAY2 · 2560×1440" }));
    await waitFor(() =>
      expect(invoke).toHaveBeenLastCalledWith("set_display_settings", { monitor: DISPLAY2, fullScreen: false }),
    );
    const fullScreen = canvas.getByRole("checkbox", { name: "Full screen" });
    await waitFor(() => expect(fullScreen).toBeEnabled());
    await expect(canvas.getByRole("radio", { name: "DISPLAY2 · 2560×1440" })).toBeChecked();

    await userEvent.click(fullScreen);
    await waitFor(() =>
      expect(invoke).toHaveBeenLastCalledWith("set_display_settings", { monitor: DISPLAY2, fullScreen: true }),
    );
    await waitFor(() => expect(fullScreen).toBeChecked());
  },
};

export const AnUnnamedDisplayIsDisabled: Story = {
  beforeEach: () => {
    backend([...twoDisplays, { id: null, label: "Display 3 · 800×600", primary: false }], {
      monitor: DISPLAY1,
      fullScreen: true,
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
  beforeEach: () => {
    backend(twoDisplays, { monitor: null, fullScreen: false }, "`big` does not fit this display: too wide");
  },
  play: async ({ canvas, userEvent }) => {
    await userEvent.click(await canvas.findByRole("radio", { name: "DISPLAY2 · 2560×1440" }));
    await expect(await canvas.findByRole("alert")).toHaveTextContent("`big` does not fit this display: too wide");
    // Nothing changed: the saved choice is still the one shown.
    await expect(canvas.getByRole("radio", { name: "Window on the primary display" })).toBeChecked();
  },
};

export const ASavedDisplayThatIsNotConnected: Story = {
  beforeEach: () => {
    backend(twoDisplays, { monitor: "\\\\.\\DISPLAY6", fullScreen: true });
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
