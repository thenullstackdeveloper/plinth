import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { act, fireEvent, render, waitFor } from "@testing-library/react";
import { beforeEach, expect, test, vi } from "vitest";

import type { RenderView, TemplateImages } from "../adapters/panelApi";
import { usePanelStore } from "../store/panelStore";
import neon from "../testing/fixtures/themes/neon.json";
import { appComponent, component, viewWith, withImage } from "../testing/views";
import { PanelMiniature } from "./PanelMiniature";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn() }));

const invokeMock = vi.mocked(invoke);
const listenMock = vi.mocked(listen);

/** The `unlisten` every subscription resolves to. */
let unlisten = vi.fn();
/** The handlers of each event the miniature listens to, by event name. */
let handlers: Record<string, ((event: { event: string; id: number; payload: unknown }) => void)[]> = {};

/** Fires `event` at every handler it has, as Rust does. */
function emit(event: string) {
  for (const handler of handlers[event] ?? []) handler({ event, id: 1, payload: null });
}

/** The backend answers with the view and the images given; an `Error` is a refusal, with its message. */
function backend(view: RenderView | Error, images: TemplateImages = {}) {
  invokeMock.mockImplementation((command: string) => {
    if (command === "render_state") return view instanceof Error ? Promise.reject(view.message) : Promise.resolve(view);
    if (command === "template_images") return Promise.resolve(images);
    if (command === "widget_looks") return Promise.resolve({});
    return Promise.reject(new Error(`unexpected command ${command}`));
  });
}

const sidebar = [appComponent("lock", "Lock", "toggle_lock"), appComponent("quit", "Quit", "quit", 1)];
const volumeUp = viewWith([[component("volume_up", "Volume up")]], { sidebar });
const browser = viewWith([[component("browser", "Browser")]], { sidebar });

/** The miniature of the panel as a window, once it has asked and listens. */
async function show() {
  const shown = render(<PanelMiniature width={900} height={300} box={{ width: 380, height: 250 }} />);
  await act(async () => {});
  return shown;
}

const root = (container: HTMLElement) => container.querySelector<HTMLElement>(".panel-miniature");
const panel = (container: HTMLElement) =>
  container.querySelector<HTMLElement>(".panel-miniature > .panel-miniature__panel > .panel");
/** The labels drawn on the keys of the page and of the sidebar. */
const labels = (container: HTMLElement) =>
  [...container.querySelectorAll(".panel .plinth-button__label")].map((label) => label.textContent);

/** How many times `command` was sent. */
const sent = (command: string) => invokeMock.mock.calls.filter(([name]) => name === command).length;

beforeEach(() => {
  invokeMock.mockReset();
  listenMock.mockReset();
  unlisten = vi.fn();
  handlers = {};
  listenMock.mockImplementation((event, handler) => {
    (handlers[event] ??= []).push(handler as (typeof handlers)[string][number]);
    return Promise.resolve(unlisten);
  });
  usePanelStore.setState(usePanelStore.getInitialState(), true);
});

test("draws the template on its own theme, out of reach", async () => {
  backend({ ...volumeUp, themeName: "neon", theme: neon.vars, sidebarSide: "left" });
  const { container } = await show();

  expect(labels(container).sort()).toEqual(["Lock", "Quit", "Volume up"]);
  const drawn = panel(container)!;
  expect(drawn.getAttribute("data-plinth-theme")).toBe("neon");
  expect(drawn.getAttribute("data-side")).toBe("left");
  const token = "--plinth-color-panel-background";
  expect(drawn.style.getPropertyValue(token)).toBe(neon.vars[token]);
  // The theme is the panel's alone.
  expect(root(container)!.style.getPropertyValue(token)).toBe("");
  // Nothing in it is reached with the keyboard or told by a screen reader.
  expect(root(container)!.hasAttribute("inert")).toBe(true);
  expect(root(container)!.getAttribute("aria-hidden")).toBe("true");
});

test("paints the still copy of what moves, though the panel always animates", async () => {
  const moving = { key: "data:image/gif;base64,AAAA", background: "data:image/gif;base64,BBBB" };
  const still = { key: "data:image/png;base64,CCCC", background: "data:image/png;base64,DDDD" };
  backend(
    viewWith([[withImage(component("fireball", "Fireball"), "t1i0")]], { motion: "always", panelBackgroundId: "t1i1" }),
    { t1i0: moving.key, "t1i0-still": still.key, t1i1: moving.background, "t1i1-still": still.background },
  );
  const { container } = await show();

  expect(container.querySelector(".plinth-button img")?.getAttribute("src")).toBe(still.key);
  expect(panel(container)?.style.backgroundImage).toContain(still.background);
  expect(panel(container)?.getAttribute("data-motion")).toBe("reduced");
});

test.each(["quality", "balanced", "performance"] as const)("with %s chosen it stands still all the same", async (movingPictures) => {
  const uri = (letters: string) => `data:image/webp;base64,${letters}`;
  backend(
    viewWith([[withImage(component("fireball", "Fireball"), "t1i0")]], { movingPictures, panelBackgroundId: "t1i0" }),
    { t1i0: uri("AAAA"), "t1i0-balanced": uri("BBBB"), "t1i0-still": uri("CCCC") },
  );
  const { container } = await show();

  expect(container.querySelector(".plinth-button img")?.getAttribute("src")).toBe(uri("CCCC"));
  expect(panel(container)?.style.backgroundImage).toContain(uri("CCCC"));
});

test("without an answer there is no panel, and it comes with the next one", async () => {
  backend(new Error("poisoned lock"));
  const { container } = await show();
  expect(sent("render_state")).toBe(1);
  expect(container.querySelector(".panel")).toBeNull();
  expect(container.textContent).toBe("");

  backend(volumeUp);
  await act(async () => emit("panel-changed"));
  expect(labels(container)).toContain("Volume up");
});

test("a later answer that fails keeps the panel there was, with no error on it", async () => {
  backend(volumeUp);
  const { container } = await show();
  expect(labels(container)).toContain("Volume up");

  backend(new Error("poisoned lock"));
  for (const [index, event] of ["panel-changed", "settings-changed", "panel-readings"].entries()) {
    await act(async () => emit(event));
    // It was asked, and refused.
    expect(sent("render_state"), event).toBe(index + 2);
    expect(labels(container), event).toContain("Volume up");
    expect(container.querySelector("[role=alert]"), event).toBeNull();
    expect(container.textContent, event).not.toContain("poisoned lock");
  }
});

test.each(["panel-changed", "settings-changed"])("%s draws the panel again, with its images", async (event) => {
  backend(volumeUp);
  const { container } = await show();
  const image = "data:image/png;base64,AAAA";
  const next = viewWith([[withImage(component("browser", "Browser"), "t2i0")]], { sidebar, sidebarSide: "left" });
  backend({ ...next, generation: 2 }, { t2i0: image });

  await act(async () => emit(event));

  expect(labels(container)).toContain("Browser");
  expect(labels(container)).not.toContain("Volume up");
  expect(panel(container)?.getAttribute("data-side")).toBe("left");
  expect(container.querySelector(".plinth-button img")?.getAttribute("src")).toBe(image);
});

test("a new reading is drawn without asking for the images, on whatever page the panel is", async () => {
  backend(viewWith([[component("clock", "13:05")], [component("browser", "Browser")]]));
  const { container } = await show();
  expect(labels(container)).toContain("13:05");
  const images = sent("template_images");

  backend(viewWith([[component("clock", "13:06")], [component("browser", "Browser")]]));
  await act(async () => emit("panel-readings"));
  expect(labels(container)).toContain("13:06");

  // The panel went to its second page meanwhile, which nobody announces.
  backend(viewWith([[component("clock", "13:06")], [component("browser", "Browser")]], { at: 1, transition: "next" }));
  await act(async () => emit("panel-readings"));
  // At once: the page before does not stay to leave.
  expect(labels(container)).toEqual(["Browser"]);
  expect(sent("template_images")).toBe(images);
});

test("it only asks: a finger on the window sends nothing", async () => {
  backend(volumeUp);
  await show();
  vi.useFakeTimers();
  try {
    fireEvent.pointerDown(document.body, { pointerType: "touch", pointerId: 2 });
    fireEvent.pointerUp(document.body, { pointerType: "touch", pointerId: 2 });
    vi.advanceTimersByTime(1000);
  } finally {
    vi.useRealTimers();
  }
  await act(async () => {
    for (const event of Object.keys(handlers)) emit(event);
  });
  expect([...new Set(invokeMock.mock.calls.map(([command]) => command))].sort()).toEqual([
    "render_state",
    "template_images",
    "widget_looks",
  ]);
});

test("stops listening on unmount", async () => {
  backend(browser);
  const { unmount } = await show();
  expect(Object.keys(handlers).sort()).toEqual(["panel-changed", "panel-readings", "settings-changed"]);
  expect(unlisten).not.toHaveBeenCalled();
  unmount();
  await waitFor(() => expect(unlisten).toHaveBeenCalledTimes(3));
});

test("stops listening when unmounted before listen resolves", async () => {
  backend(browser);
  const resolvers: ((fn: () => void) => void)[] = [];
  listenMock.mockImplementation(
    () => new Promise((resolve) => resolvers.push(resolve as (fn: () => void) => void)),
  );
  const { unmount } = await show();
  unmount();
  expect(resolvers).toHaveLength(3);
  expect(unlisten).not.toHaveBeenCalled();
  await act(async () => resolvers.forEach((resolve) => resolve(unlisten)));
  expect(unlisten).toHaveBeenCalledTimes(3);
});
