import { invoke } from "@tauri-apps/api/core";
import { beforeEach, expect, test, vi } from "vitest";

import type { NavIntent, RenderView } from "../adapters/panelApi";
import contract from "../testing/fixtures/view-contract.json";
import { appComponent, component, viewWith } from "../testing/views";
import { usePanelStore } from "./panelStore";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));

const invokeMock = vi.mocked(invoke);

beforeEach(() => {
  invokeMock.mockReset();
  usePanelStore.setState(usePanelStore.getInitialState(), true);
});

test("navigate asks the backend and keeps the view it returns", async () => {
  const before = viewWith([[component("a")], [component("b")]]);
  const after = viewWith([[component("a")], [component("b")]], { at: 1, transition: "next" });
  usePanelStore.setState({ view: before });
  invokeMock.mockResolvedValue(after);

  await usePanelStore.getState().navigate({ kind: "nextPage" });

  expect(invokeMock).toHaveBeenCalledWith("navigate", { intent: { kind: "nextPage" } });
  expect(usePanelStore.getState().view).toEqual(after);
});

test("a failed press keeps the view and records the error", async () => {
  const view = viewWith([[component("a")]]);
  usePanelStore.setState({ view });
  invokeMock.mockRejectedValue("action: unknown");

  await usePanelStore.getState().press("a", "root/p0");

  expect(usePanelStore.getState().view).toBe(view);
  expect(usePanelStore.getState().error).toBe("action: unknown");
});

test("press keeps the view the backend returns", async () => {
  const before = viewWith([[component("a")]]);
  const after = viewWith([[component("a")]], { locked: true });
  usePanelStore.setState({ view: before });
  invokeMock.mockResolvedValue(after);

  await usePanelStore.getState().press("a", "root/p0");

  expect(invokeMock).toHaveBeenCalledWith("press", { componentId: "a", viewKey: "root/p0" });
  expect(usePanelStore.getState().view).toEqual(after);
});

test("press sends the gesture only when it is not a tap", async () => {
  const view = viewWith([[{ ...component("a"), longPress: { enabled: true } }]]);
  usePanelStore.setState({ view });
  invokeMock.mockResolvedValue(view);

  // A tap, as before gestures: the component and the view only.
  await usePanelStore.getState().pressButton(view.view.page.components[0], "root/p0");
  expect(invokeMock).toHaveBeenLastCalledWith("press", { componentId: "a", viewKey: "root/p0" });

  // A long press made with a finger says both.
  await usePanelStore.getState().pressButton(view.view.page.components[0], "root/p0", true, "longPress");
  expect(invokeMock).toHaveBeenLastCalledWith("press", {
    componentId: "a",
    viewKey: "root/p0",
    touch: true,
    gesture: "longPress",
  });

  // With the mouse, the gesture alone.
  await usePanelStore.getState().press("a", "root/p0", false, "longPress");
  expect(invokeMock).toHaveBeenLastCalledWith("press", { componentId: "a", viewKey: "root/p0", gesture: "longPress" });
});

test("a dropped press keeps the view and the error", async () => {
  const view = viewWith([[component("a")]]);
  usePanelStore.setState({ view, error: "action: unknown" });
  invokeMock.mockResolvedValue(null);

  await usePanelStore.getState().press("a", "root/p0");

  expect(usePanelStore.getState().view).toBe(view);
  expect(usePanelStore.getState().error).toBe("action: unknown");
});

test("showTemplateError keeps the error and dismissTemplateError clears it", () => {
  const view = viewWith([[component("a")]]);
  usePanelStore.setState({ view });
  const error = { name: "broken", message: "components `a` and `b` share a cell on page 0" };

  usePanelStore.getState().showTemplateError(error);

  expect(usePanelStore.getState().templateError).toEqual(error);
  // The panel keeps its template.
  expect(usePanelStore.getState().view).toBe(view);
  expect(invokeMock).not.toHaveBeenCalled();

  usePanelStore.getState().dismissTemplateError();

  expect(usePanelStore.getState().templateError).toBeNull();
  expect(usePanelStore.getState().view).toBe(view);
});

test("pressButton on an enabled Quit opens the prompt and sends nothing", async () => {
  usePanelStore.setState({ view: viewWith([[component("a")]]) });

  await usePanelStore.getState().pressButton(appComponent("quit", "Quit", "quit"), "root/p0", true);

  expect(usePanelStore.getState().quitPrompt).toEqual({ componentId: "quit", viewKey: "root/p0", touch: true });
  expect(invokeMock).not.toHaveBeenCalled();
});

test("pressButton on any other button presses at once", async () => {
  const view = viewWith([[component("a")]]);
  usePanelStore.setState({ view });
  invokeMock.mockResolvedValue(view);

  await usePanelStore.getState().pressButton(component("a"), "root/p0", true);

  expect(invokeMock).toHaveBeenCalledWith("press", { componentId: "a", viewKey: "root/p0", touch: true });
  expect(usePanelStore.getState().quitPrompt).toBeNull();
});

test("confirming sends the press Quit would have sent", async () => {
  const view = viewWith([[component("a")]]);
  usePanelStore.setState({ view, quitPrompt: { componentId: "quit", viewKey: "root/p0", touch: true } });
  invokeMock.mockResolvedValue(view);

  await usePanelStore.getState().confirmQuit();

  expect(invokeMock).toHaveBeenCalledWith("press", { componentId: "quit", viewKey: "root/p0", touch: true });
  expect(usePanelStore.getState().quitPrompt).toBeNull();
});

test("confirming closes the prompt before the press answers", async () => {
  const view = viewWith([[component("a")]]);
  usePanelStore.setState({ view, quitPrompt: { componentId: "quit", viewKey: "root/p0", touch: false } });
  let answer!: (v: RenderView) => void;
  invokeMock.mockReturnValue(new Promise<RenderView>((resolve) => (answer = resolve)));

  const confirming = usePanelStore.getState().confirmQuit();
  // The press is on its way and the question is already gone.
  expect(invokeMock).toHaveBeenCalledWith("press", { componentId: "quit", viewKey: "root/p0" });
  expect(usePanelStore.getState().quitPrompt).toBeNull();
  answer(view);
  await confirming;
});

test("cancelQuit sends nothing", () => {
  usePanelStore.setState({
    view: viewWith([[component("a")]]),
    quitPrompt: { componentId: "quit", viewKey: "root/p0", touch: true },
  });

  usePanelStore.getState().cancelQuit();

  expect(usePanelStore.getState().quitPrompt).toBeNull();
  expect(invokeMock).not.toHaveBeenCalled();
});

type CallStep = { call: string; args: Record<string, unknown>; answer: RenderView };
type Sequence = { name: string; steps: (CallStep | { event: string })[] };

/** What the store holds: the view, its images and errors, and what it does. Nothing it would deduce. */
const STATE_KEYS = [
  "cancelQuit",
  "confirmQuit",
  "dismissTemplateError",
  "error",
  "images",
  "load",
  "navigate",
  "press",
  "pressButton",
  "quitPrompt",
  "refresh",
  "releasePress",
  "showTemplateError",
  "templateError",
  "view",
];

test.each((contract.sequences as unknown as Sequence[]).map((s) => [s.name, s] as const))(
  "the store keeps every answer Rust recorded, as it is: %s",
  async (_, sequence) => {
    const store = usePanelStore.getState();
    for (const [i, step] of sequence.steps.entries()) {
      // A template picked in the tray: the store only hears of it by asking again.
      if ("event" in step) continue;
      invokeMock.mockReset();
      invokeMock.mockImplementation((cmd) => Promise.resolve(cmd === "template_images" ? {} : step.answer));
      const { componentId, viewKey, intent } = step.args as { componentId: string; viewKey: string; intent: NavIntent };
      if (step.call === "render_state") await store.load();
      else if (step.call === "press") await store.press(componentId, viewKey);
      else if (step.call === "navigate") await store.navigate(intent);
      else throw new Error(`no store call for ${step.call}`);

      const sent = invokeMock.mock.calls.filter(([cmd]) => cmd !== "template_images").at(-1);
      expect(sent, `step ${i}`).toEqual(Object.keys(step.args).length === 0 ? [step.call] : [step.call, step.args]);
      expect(usePanelStore.getState().view, `step ${i}`).toEqual(step.answer);
    }
    expect(Object.keys(usePanelStore.getState()).sort()).toEqual(STATE_KEYS);
  },
);

test("a release waits for its down press and keeps the view it returns", async () => {
  const before = viewWith([[component("a")]]);
  const repeating = viewWith([[{ ...component("a"), repeats: true, active: { kind: "repeat", everyMs: 100 } }]]);
  const after = viewWith([[{ ...component("a"), repeats: true }]]);
  usePanelStore.setState({ view: before });
  let answerDown: (view: RenderView) => void = () => {};
  invokeMock.mockImplementation((cmd) =>
    cmd === "press" ? new Promise((resolve) => (answerDown = resolve)) : Promise.resolve(after),
  );

  // The pointer goes down and lifts before Rust answered the down press.
  const down = usePanelStore.getState().press("a", "root/p0", true, "down");
  const release = usePanelStore.getState().releasePress("a");
  await Promise.resolve();
  expect(invokeMock).toHaveBeenCalledTimes(1);
  expect(invokeMock).toHaveBeenLastCalledWith("press", { componentId: "a", viewKey: "root/p0", touch: true, gesture: "down" });

  // Only once Rust started the repeat does the release go, so it stops it.
  answerDown(repeating);
  await Promise.all([down, release]);
  expect(invokeMock).toHaveBeenCalledTimes(2);
  expect(invokeMock).toHaveBeenLastCalledWith("release_press", { componentId: "a" });
  expect(usePanelStore.getState().view).toEqual(after);

  // With no down press waiting, a release goes at once.
  invokeMock.mockClear();
  invokeMock.mockResolvedValue(after);
  await usePanelStore.getState().releasePress("a");
  expect(invokeMock).toHaveBeenCalledWith("release_press", { componentId: "a" });
});

test("a failed release keeps the view and records the error", async () => {
  const view = viewWith([[component("a")]]);
  usePanelStore.setState({ view });
  invokeMock.mockRejectedValue("poisoned");

  await usePanelStore.getState().releasePress("a");

  expect(usePanelStore.getState().view).toBe(view);
  expect(usePanelStore.getState().error).toBe("poisoned");
});

test("refresh keeps the view on screen with its new values, without the images", async () => {
  const before = viewWith([[component("clock", "13:05")]]);
  const after = viewWith([[component("clock", "13:06")]]);
  usePanelStore.setState({ view: before, images: { t1i0: "data:image/png;base64,AA==" }, error: "kept" });
  invokeMock.mockResolvedValue(after);

  await usePanelStore.getState().refresh();

  expect(invokeMock.mock.calls).toStrictEqual([["render_state"]]);
  expect(usePanelStore.getState().view).toEqual(after);
  // The images and an error a press left stay.
  expect(usePanelStore.getState().images).toEqual({ t1i0: "data:image/png;base64,AA==" });
  expect(usePanelStore.getState().error).toBe("kept");
});

test("refresh drops a view of another page or template", async () => {
  const before = viewWith([[component("clock", "13:05")], [component("b")]]);
  usePanelStore.setState({ view: before });

  // Another page: a change of page is on its way and wins.
  invokeMock.mockResolvedValue(viewWith([[component("clock", "13:06")], [component("b")]], { at: 1 }));
  await usePanelStore.getState().refresh();
  expect(usePanelStore.getState().view).toBe(before);

  // The same page of another template: its images are not here yet.
  invokeMock.mockResolvedValue({ ...viewWith([[component("clock", "13:06")], [component("b")]]), generation: 2 });
  await usePanelStore.getState().refresh();
  expect(usePanelStore.getState().view).toBe(before);
  expect(invokeMock.mock.calls.filter(([command]) => command === "template_images")).toEqual([]);
});

test("refresh before the first view keeps none", async () => {
  invokeMock.mockResolvedValue(viewWith([[component("clock", "13:06")]]));
  await usePanelStore.getState().refresh();
  expect(usePanelStore.getState().view).toBeNull();
});
