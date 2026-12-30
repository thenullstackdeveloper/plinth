import type { Meta, StoryObj } from "@storybook/react-vite";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { expect, mocked, waitFor } from "storybook/test";

import type { LanguageSettings, RenderView } from "../adapters/panelApi";
import { usePanelStore } from "../store/panelStore";
import cristal from "../testing/fixtures/themes/cristal.json";
import defaultTheme from "../testing/fixtures/themes/default.json";
import { component, viewWith } from "../testing/views";
import { App } from "./App";

const volumeUp = component("volume_up", "Volume up");

/** Plinth in the language of the system, English. */
const ENGLISH: LanguageSettings = { chosen: null, system: "en", offered: [{ tag: "en", name: "English" }] };

/**
 * Rust's answers as the panel starts: the view, English as the language,
 * and `[]` for `startup_errors`, as everything loaded. Any other command answers `null`,
 * never the view: the view taken for an error would show its card.
 */
async function answerAsRust(command: string): Promise<unknown> {
  if (command === "startup_errors") return [];
  if (command === "language_settings") return ENGLISH;
  return command === "render_state" ? viewWith([[volumeUp]]) : null;
}

const meta = {
  title: "Views/App",
  component: App,
  parameters: { window: "app" },
  beforeEach: () => {
    usePanelStore.setState(usePanelStore.getInitialState(), true);
    mocked(listen).mockResolvedValue(() => {});
    mocked(invoke).mockReset();
    mocked(invoke).mockImplementation(answerAsRust);
  },
} satisfies Meta<typeof App>;

export default meta;
type Story = StoryObj<typeof meta>;

export const LoadsTheView: Story = {
  name: "Loaded",
  play: async ({ canvas, canvasElement }) => {
    await expect(await canvas.findByRole("button", { name: "Volume up" })).toBeVisible();
    await expect(invoke).toHaveBeenCalledWith("render_state");
    // The app's own panel fills the window, as in the app.
    const panel = canvasElement.querySelector("main > .panel")?.getBoundingClientRect();
    await expect([panel?.width, panel?.height]).toEqual([900, 300]);
    // Everything loaded: no card says it did not.
    await waitFor(() => expect(invoke).toHaveBeenCalledWith("startup_errors"));
    await expect(canvas.queryByRole("alert")).toBeNull();
  },
};

/** The card of a file that did not load lies over the panel, as over the window in the app. */
export const LaunchersErrorOverThePanel: Story = {
  tags: ["!dev", "!autodocs"],
  beforeEach: () => {
    mocked(invoke).mockImplementation(async (cmd: string) => {
      if (cmd === "render_state") return viewWith([[volumeUp]]);
      if (cmd === "startup_errors") return [{ name: "launchers.json", message: "line 3: expected a list", original: null }];
      return answerAsRust(cmd);
    });
  },
  play: async ({ canvas, canvasElement }) => {
    await expect(await canvas.findByRole("alert")).toHaveTextContent("launchers.json");
    const frame = canvasElement.querySelector("main > .panel")?.getBoundingClientRect();
    const layer = canvasElement.querySelector(".template-error-layer")?.getBoundingClientRect();
    await expect([layer?.left, layer?.top, layer?.width, layer?.height]).toEqual([frame?.left, frame?.top, frame?.width, frame?.height]);
  },
};

/** Rust refuses every press on `view`. */
function refusing(view: RenderView) {
  mocked(invoke).mockImplementation((cmd: string) => {
    if (cmd === "render_state") return Promise.resolve(view);
    return cmd === "press"
      ? Promise.reject("Windows did not accept the key: SendInput delivered 0 of 2 events")
      : answerAsRust(cmd);
  });
}

/** `color` as the browser computes it: a hexadecimal colour of a theme as `rgb(…)`. */
function computed(color: string): string {
  const probe = document.createElement("span");
  probe.style.color = color;
  document.body.append(probe);
  const value = getComputedStyle(probe).color;
  probe.remove();
  return value;
}

/** Presses the key and expects the strip in the colours and the type of `theme`. */
async function failsIn(
  theme: Record<string, string>,
  { canvas, userEvent }: Pick<Parameters<NonNullable<Story["play"]>>[0], "canvas" | "userEvent">,
) {
  await userEvent.click(await canvas.findByRole("button", { name: "Volume up" }));
  const alert = await canvas.findByRole("alert");
  await expect([...alert.children].map((line) => line.textContent)).toEqual([
    '"Volume up" did not work',
    "Windows did not accept the key: SendInput delivered 0 of 2 events",
  ]);
  const style = getComputedStyle(alert);
  await expect(style.backgroundColor).toBe(computed(theme["--plinth-color-sidebar-background"]));
  await expect(style.color).toBe(computed(theme["--plinth-color-button-text-rest"]));
  await expect(style.borderTopColor).toBe(computed(theme["--plinth-color-button-border"]));
  await expect(style.fontFamily.replaceAll('"', "")).toBe(theme["--plinth-font-label-family"]);
}

export const ShowsTheError: Story = {
  name: "Error",
  beforeEach: () => refusing(viewWith([[volumeUp]])),
  play: async (context) => failsIn(defaultTheme.vars, context),
};

/** The strip follows the theme of the template on screen. */
export const ShowsTheErrorInAnotherTheme: Story = {
  tags: ["!dev", "!autodocs"],
  beforeEach: () => refusing(viewWith([[volumeUp]], { themeName: "cristal", theme: cristal.vars })),
  play: async (context) => {
    await expect(cristal.vars["--plinth-color-sidebar-background"]).not.toBe(
      defaultTheme.vars["--plinth-color-sidebar-background"],
    );
    await failsIn(cristal.vars, context);
  },
};

/** With no view there is no panel: the strip is still there, on the default theme. */
export const ShowsAFailedLoad: Story = {
  tags: ["!dev", "!autodocs"],
  beforeEach: () => {
    mocked(invoke).mockImplementation((cmd: string) =>
      cmd === "default_theme" ? Promise.resolve(defaultTheme.vars) : Promise.reject("poisoned lock"),
    );
  },
  play: async ({ canvas, canvasElement }) => {
    const alert = await canvas.findByRole("alert");
    await expect(alert).toHaveTextContent("The panel did not load");
    await waitFor(() =>
      expect(getComputedStyle(alert).backgroundColor).toBe(computed(defaultTheme.vars["--plinth-color-sidebar-background"])),
    );
    // At the bottom of the window, inside it.
    const frame = canvasElement.querySelector("main")?.getBoundingClientRect();
    const strip = alert.getBoundingClientRect();
    await expect((frame?.bottom ?? 0) - strip.bottom).toBe(parseFloat(defaultTheme.vars["--plinth-size-page-padding"]));
  },
};

export const ReloadsOnPanelChanged: Story = {
  tags: ["!dev", "!autodocs"],
  play: async ({ canvas }) => {
    await canvas.findByRole("button", { name: "Volume up" });
    await waitFor(() => expect(listen).toHaveBeenCalledWith("panel-changed", expect.any(Function)));
    // Found by its event, not by its position: the app listens to more than one.
    const call = mocked(listen).mock.calls.find(([event]) => event === "panel-changed");
    if (!call) throw new Error("no panel-changed listener");
    const handler = call[1] as (event: { payload: null }) => void;

    mocked(invoke).mockResolvedValue(viewWith([[component("action_1", "Action 1")]]));
    handler({ payload: null });

    await expect(await canvas.findByRole("button", { name: "Action 1" })).toBeVisible();
  },
};
