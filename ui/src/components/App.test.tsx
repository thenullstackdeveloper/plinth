import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { act, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, expect, test, vi } from "vitest";

import type { RenderView } from "../adapters/panelApi";
import { usePanelStore } from "../store/panelStore";
import { component, viewWith } from "../testing/views";
import { App } from "./App";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn() }));

const invokeMock = vi.mocked(invoke);
const listenMock = vi.mocked(listen);

/** The `unlisten` every subscription resolves to. */
let unlisten = vi.fn();
/** The handler of each event the app listens to, by event name. */
let handlers: Record<string, (event: { event: string; id: number; payload: unknown }) => void> = {};

/** Fires `event` with `payload` at its handler, as Rust does. */
function emit(event: string, payload: unknown = null) {
  handlers[event]?.({ event, id: 1, payload });
}

const worldMap = component("world_map", "World map");

/** The backend answers `press` with the view, as the Tauri command does. */
function backend(view: RenderView, onPress: () => Promise<unknown> = () => Promise.resolve(view)) {
  invokeMock.mockImplementation((command: string) => {
    if (command === "render_state") return Promise.resolve(view);
    if (command === "press") return onPress();
    return Promise.reject(new Error(`unexpected command ${command}`));
  });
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
  usePanelStore.setState(usePanelStore.getInitialState(), true);
});

afterEach(() => {
  window.location.hash = "";
});

test("renders the buttons of the current page", async () => {
  backend(viewWith([[worldMap]]));
  render(<App />);
  expect(await screen.findByRole("button", { name: "World map" })).toBeTruthy();
});

test("pressing a button calls press with its id", async () => {
  backend(viewWith([[worldMap]]));
  render(<App />);
  await userEvent.click(await screen.findByRole("button", { name: "World map" }));
  expect(invokeMock).toHaveBeenCalledWith("press", { componentId: "world_map", viewKey: "root/p0" });
});

test("falls back to the id when there is no label", async () => {
  backend(viewWith([[component("world_map", null)]]));
  render(<App />);
  expect(await screen.findByRole("button", { name: "world_map" })).toBeTruthy();
});

test("shows the error when press fails", async () => {
  backend(viewWith([[worldMap]]), () => Promise.reject("unknown"));
  render(<App />);
  await userEvent.click(await screen.findByRole("button", { name: "World map" }));
  const alert = await screen.findByRole("alert");
  expect([...alert.children].map((line) => line.textContent)).toEqual(['"World map" did not work', "unknown"]);
  // Over the page, so the sidebar stays free.
  expect(alert.parentElement).toBe(screen.getByRole("region", { name: "Page" }));
});

test("with no view, a failed load still shows, on the default theme", async () => {
  invokeMock.mockImplementation((command: string) =>
    command === "default_theme"
      ? Promise.resolve({ "--plinth-color-sidebar-background": "#191b26" })
      : Promise.reject("poisoned lock"),
  );
  render(<App />);
  const alert = await screen.findByRole("alert");
  expect([...alert.children].map((line) => line.textContent)).toEqual(["The panel did not load", "poisoned lock"]);
  await waitFor(() =>
    expect(alert.parentElement?.style.getPropertyValue("--plinth-color-sidebar-background")).toBe("#191b26"),
  );
  await userEvent.click(alert);
  expect(screen.queryByRole("alert")).toBeNull();
});

test("renders the buttons of the current page, not the first", async () => {
  backend(viewWith([[worldMap], [component("bags", "Bags")]], { at: 1 }));
  render(<App />);
  expect(await screen.findByRole("button", { name: "Bags" })).toBeTruthy();
  expect(screen.queryByRole("button", { name: "World map" })).toBeNull();
});

test("reloads the view when the panel changes", async () => {
  backend(viewWith([[worldMap]]));
  render(<App />);
  await screen.findByRole("button", { name: "World map" });
  expect(listenMock).toHaveBeenCalledWith("panel-changed", expect.any(Function));

  backend(viewWith([[component("action_1", "Action 1")]]));
  await act(async () => emit("panel-changed"));

  expect(await screen.findByRole("button", { name: "Action 1" })).toBeTruthy();
  expect(invokeMock.mock.calls.filter(([command]) => command === "render_state")).toHaveLength(2);
});

test("redraws a value that changed, without asking for the images", async () => {
  backend(viewWith([[component("clock", "13:05")]]));
  render(<App />);
  await screen.findByText("13:05");
  expect(listenMock).toHaveBeenCalledWith("panel-readings", expect.any(Function));
  const images = () => invokeMock.mock.calls.filter(([command]) => command === "template_images");
  const asked = images().length;

  backend(viewWith([[component("clock", "13:06")]]));
  await act(async () => emit("panel-readings"));

  expect(await screen.findByText("13:06")).toBeTruthy();
  expect(images()).toHaveLength(asked);
});

test("shows why a template did not load, over the panel, until Close", async () => {
  backend(viewWith([[worldMap]]));
  render(<App />);
  await screen.findByRole("button", { name: "World map" });
  expect(listenMock).toHaveBeenCalledWith("template-error", expect.any(Function));

  const message = "components `a` and `b` share a cell on page 0";
  await act(async () => emit("template-error", { name: "broken", message }));

  const alert = await screen.findByRole("alert");
  expect(alert.textContent).toContain("`broken` did not load");
  expect(alert.textContent).toContain(message);
  // The panel keeps its template, and is not asked for it again.
  expect(screen.getByRole("button", { name: "World map" })).toBeTruthy();
  expect(invokeMock.mock.calls.filter(([command]) => command === "render_state")).toHaveLength(1);

  await userEvent.click(screen.getByRole("button", { name: "Close" }));
  expect(screen.queryByRole("alert")).toBeNull();
});

test("tells on start why launchers.json was not read", async () => {
  const message = "launchers.json is not valid: expected value at line 1 column 1. No launcher is shown";
  invokeMock.mockImplementation((command: string) => {
    if (command === "render_state") return Promise.resolve(viewWith([[worldMap]]));
    if (command === "launchers_error") return Promise.resolve({ name: "launchers.json", message });
    return Promise.reject(new Error(`unexpected command ${command}`));
  });
  render(<App />);

  const alert = await screen.findByRole("alert");
  expect(alert.textContent).toContain("`launchers.json` did not load");
  expect(alert.textContent).toContain(message);
  expect(screen.getByRole("button", { name: "World map" })).toBeTruthy();
  // Asked once, as the panel starts.
  expect(invokeMock.mock.calls.filter(([command]) => command === "launchers_error")).toHaveLength(1);
});

test("shows no card when launchers.json was read", async () => {
  invokeMock.mockImplementation((command: string) => {
    if (command === "render_state") return Promise.resolve(viewWith([[worldMap]]));
    if (command === "launchers_error") return Promise.resolve(null);
    return Promise.reject(new Error(`unexpected command ${command}`));
  });
  render(<App />);
  await screen.findByRole("button", { name: "World map" });
  await act(async () => {});
  expect(invokeMock.mock.calls.filter(([command]) => command === "launchers_error")).toHaveLength(1);
  expect(screen.queryByRole("alert")).toBeNull();
});

// Three subscriptions: `panel-changed`, `panel-readings` and `template-error`.
test("stops listening on unmount", async () => {
  backend(viewWith([[worldMap]]));
  const { unmount } = render(<App />);
  await screen.findByRole("button", { name: "World map" });
  unmount();
  expect(unlisten).toHaveBeenCalledTimes(3);
});

test("stops listening when unmounted before listen resolves", async () => {
  backend(viewWith([[worldMap]]));
  const resolvers: ((fn: () => void) => void)[] = [];
  listenMock.mockImplementation(
    () => new Promise((resolve) => resolvers.push(resolve as (fn: () => void) => void)),
  );
  const { unmount } = render(<App />);
  unmount();
  expect(unlisten).not.toHaveBeenCalled();
  expect(resolvers).toHaveLength(3);
  await act(async () => resolvers.forEach((resolve) => resolve(unlisten)));
  expect(unlisten).toHaveBeenCalledTimes(3);
});

test("renders the settings view on #settings and not the panel", async () => {
  invokeMock.mockImplementation((command: string) => {
    if (command === "render_state") return Promise.resolve(viewWith([[worldMap]]));
    if (command === "list_displays") {
      return Promise.resolve([{ id: "\\\\.\\DISPLAY1", label: "DISPLAY1 · 1920×1080 (primary)", primary: true }]);
    }
    if (command === "display_settings") return Promise.resolve({ monitor: null, fullScreen: false });
    return Promise.reject(new Error(`unexpected command ${command}`));
  });
  window.location.hash = "#settings";
  render(<App />);
  expect(await screen.findByRole("group", { name: "Display" })).toBeTruthy();
  expect(screen.queryAllByRole("button")).toHaveLength(0);
  // It listens only to what makes it read the settings again: its window may
  // listen, and nothing else (`capabilities/settings.json`).
  await waitFor(() => expect(listenMock).toHaveBeenCalledTimes(2));
  expect(listenMock.mock.calls.map(([event]) => event).sort()).toEqual(["panel-changed", "settings-changed"]);
});
