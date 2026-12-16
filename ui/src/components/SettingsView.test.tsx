import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { act, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, expect, test, vi } from "vitest";

import type { DisplaySettings } from "../adapters/panelApi";
import { SettingsView } from "./SettingsView";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn() }));

const invokeMock = vi.mocked(invoke);
const listenMock = vi.mocked(listen);

/** The `unlisten` every subscription resolves to. */
let unlisten = vi.fn();
/** The handler of each event the view listens to, by event name. */
let handlers: Record<string, (event: { event: string; id: number; payload: unknown }) => void> = {};

/** Fires `event` at its handler, as Rust does. */
function emit(event: string) {
  handlers[event]?.({ event, id: 1, payload: null });
}

/** The settings the backend holds now: the commands change them, and a test can too. */
let saved: DisplaySettings;

/**
 * The backend answers the settings with `fitRows` by `fitCols`, and no display;
 * `set_keep_mouse_off` and `set_sidebar_side` save what they get and answer with
 * all the settings.
 */
function backend(fitRows: number, fitCols: number, patch: Partial<DisplaySettings> = {}) {
  saved = {
    monitor: null,
    fullScreen: false,
    keySize: "medium",
    layout: "fill",
    motion: "always",
    keepMouseOff: true,
    sidebarSide: "right",
    fitRows,
    fitCols,
    ...patch,
  };
  invokeMock.mockImplementation((command: string, args?: unknown) => {
    if (command === "list_displays") return Promise.resolve([]);
    if (command === "display_settings") return Promise.resolve(saved);
    if (command === "fit_settings_window") return Promise.resolve();
    if (command === "set_keep_mouse_off") {
      saved = { ...saved, keepMouseOff: (args as { on: boolean }).on };
      return Promise.resolve(saved);
    }
    if (command === "set_sidebar_side") {
      saved = { ...saved, sidebarSide: (args as { side: DisplaySettings["sidebarSide"] }).side };
      return Promise.resolve(saved);
    }
    return Promise.reject(new Error(`unexpected command ${command}`));
  });
}

/** How many times the view asked for the settings. */
function reads(): number {
  return invokeMock.mock.calls.filter(([command]) => command === "display_settings").length;
}

beforeEach(() => {
  invokeMock.mockReset();
  listenMock.mockReset();
  unlisten = vi.fn();
  handlers = {};
  listenMock.mockImplementation((event, handler) => {
    handlers[event] = handler as (typeof handlers)[string];
    return Promise.resolve(unlisten);
  });
});

test("the key size says the grid that fits the panel", async () => {
  backend(3, 8);
  render(<SettingsView />);
  const hint = await screen.findByText("Your panel fits up to 3 rows × 8 keys");
  expect(hint.id).toBe("fit-hint");
  expect(screen.getByRole("group", { name: "Key size" }).getAttribute("aria-describedby")).toBe(
    "key-size-hint fit-hint",
  );
});

test("one row and one key are named in the singular", async () => {
  backend(1, 1);
  render(<SettingsView />);
  expect(await screen.findByText("Your panel fits up to 1 row × 1 key")).toBeTruthy();
});

test("the mouse box shows the saved choice with its line, and sends a change", async () => {
  backend(3, 8);
  render(<SettingsView />);
  const box = await screen.findByRole("checkbox", { name: "Keep the mouse off the panel" });
  expect(box).toHaveProperty("checked", true);
  expect(box.getAttribute("aria-describedby")).toBe("mouse-hint");
  const hint = screen.getByText("Only while the panel is full screen, on a display that is not the main one");
  expect(hint.id).toBe("mouse-hint");

  await userEvent.click(box);

  expect(invokeMock).toHaveBeenCalledWith("set_keep_mouse_off", { on: false });
  await waitFor(() => expect(box).toHaveProperty("checked", false));
});

test("the sidebar side shows the saved side, and sends another", async () => {
  backend(3, 8);
  render(<SettingsView />);
  const group = await screen.findByRole("group", { name: "Sidebar side" });
  const right = screen.getByRole("radio", { name: "Right" });
  const left = screen.getByRole("radio", { name: "Left" });
  expect(group.contains(right) && group.contains(left)).toBe(true);
  expect(right).toHaveProperty("checked", true);
  expect(left).toHaveProperty("checked", false);

  await userEvent.click(left);

  expect(invokeMock).toHaveBeenCalledWith("set_sidebar_side", { side: "left" });
  await waitFor(() => expect(left).toHaveProperty("checked", true));
  expect(right).toHaveProperty("checked", false);
});

test("a press that changes a setting reads the settings again", async () => {
  backend(3, 8);
  render(<SettingsView />);
  const box = await screen.findByRole("checkbox", { name: "Keep the mouse off the panel" });
  await waitFor(() => expect(handlers["settings-changed"]).toBeDefined());
  const before = reads();

  saved = { ...saved, keepMouseOff: false };
  await act(async () => emit("settings-changed"));

  expect(reads()).toBe(before + 1);
  await waitFor(() => expect(box).toHaveProperty("checked", false));
});

test("a change of the panel reads the settings again", async () => {
  backend(3, 8);
  render(<SettingsView />);
  const right = await screen.findByRole("radio", { name: "Right" });
  await waitFor(() => expect(handlers["panel-changed"]).toBeDefined());
  const before = reads();

  saved = { ...saved, sidebarSide: "left" };
  await act(async () => emit("panel-changed"));

  expect(reads()).toBe(before + 1);
  await waitFor(() => expect(screen.getByRole("radio", { name: "Left" })).toHaveProperty("checked", true));
  expect(right).toHaveProperty("checked", false);
});

test("stops listening on unmount", async () => {
  backend(3, 8);
  const { unmount } = render(<SettingsView />);
  await screen.findByRole("checkbox", { name: "Keep the mouse off the panel" });
  await waitFor(() => expect(Object.keys(handlers).sort()).toEqual(["panel-changed", "settings-changed"]));
  unmount();
  expect(unlisten).toHaveBeenCalledTimes(2);
});

test("stops listening when unmounted before listen resolves", async () => {
  backend(3, 8);
  const resolvers: ((fn: () => void) => void)[] = [];
  listenMock.mockImplementation(
    () => new Promise((resolve) => resolvers.push(resolve as (fn: () => void) => void)),
  );
  const { unmount } = render(<SettingsView />);
  unmount();
  expect(resolvers).toHaveLength(2);
  await act(async () => resolvers.forEach((resolve) => resolve(unlisten)));
  expect(unlisten).toHaveBeenCalledTimes(2);
});
