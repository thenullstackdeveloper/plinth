import type { Meta, StoryObj } from "@storybook/react-vite";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { expect, mocked, waitFor } from "storybook/test";

import { usePanelStore } from "../store/panelStore";
import { component, viewWith } from "../testing/views";
import { App } from "./App";

const worldMap = component("world_map", "World map");

/**
 * Rust's answers as the panel starts: the view, and `null` for
 * `launchers_error`, as `launchers.json` was read. Any other command answers
 * `null` too, never the view: the view taken for an error would show its card.
 */
async function answerAsRust(command: string): Promise<unknown> {
  return command === "render_state" ? viewWith([[worldMap]]) : null;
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
    await expect(await canvas.findByRole("button", { name: "World map" })).toBeVisible();
    await expect(invoke).toHaveBeenCalledWith("render_state");
    // The app's own panel fills the window, as in the app.
    const panel = canvasElement.querySelector("main > .panel")?.getBoundingClientRect();
    await expect([panel?.width, panel?.height]).toEqual([900, 300]);
    // `launchers.json` was read: no card says it was not.
    await waitFor(() => expect(invoke).toHaveBeenCalledWith("launchers_error"));
    await expect(canvas.queryByRole("alert")).toBeNull();
  },
};

/** The card of a file that did not load lies over the panel, as over the window in the app. */
export const LaunchersErrorOverThePanel: Story = {
  tags: ["!dev", "!autodocs"],
  beforeEach: () => {
    mocked(invoke).mockImplementation(async (cmd: string) => {
      if (cmd === "render_state") return viewWith([[worldMap]]);
      if (cmd === "launchers_error") return { name: "launchers.json", message: "line 3: expected a list" };
      return null;
    });
  },
  play: async ({ canvas, canvasElement }) => {
    await expect(await canvas.findByRole("alert")).toHaveTextContent("launchers.json");
    const frame = canvasElement.querySelector("main > .panel")?.getBoundingClientRect();
    const layer = canvasElement.querySelector(".template-error-layer")?.getBoundingClientRect();
    await expect([layer?.left, layer?.top, layer?.width, layer?.height]).toEqual([frame?.left, frame?.top, frame?.width, frame?.height]);
  },
};

export const ShowsTheError: Story = {
  name: "Error",
  beforeEach: () => {
    mocked(invoke).mockImplementation((cmd: string) =>
      cmd === "render_state" ? Promise.resolve(viewWith([[worldMap]])) : Promise.reject("action: unknown"),
    );
  },
  play: async ({ canvas, userEvent }) => {
    await userEvent.click(await canvas.findByRole("button", { name: "World map" }));
    await expect(await canvas.findByRole("alert")).toHaveTextContent("action: unknown");
  },
};

export const ReloadsOnPanelChanged: Story = {
  tags: ["!dev", "!autodocs"],
  play: async ({ canvas }) => {
    await canvas.findByRole("button", { name: "World map" });
    await waitFor(() => expect(listen).toHaveBeenCalledWith("panel-changed", expect.any(Function)));
    // Found by its event, not by its position: the app listens to more than one.
    const call = mocked(listen).mock.calls.find(([event]) => event === "panel-changed");
    if (!call) throw new Error("no panel-changed listener");
    const handler = call[1] as () => void;

    mocked(invoke).mockResolvedValue(viewWith([[component("action_1", "Action 1")]]));
    handler();

    await expect(await canvas.findByRole("button", { name: "Action 1" })).toBeVisible();
  },
};
