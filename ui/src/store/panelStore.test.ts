import { invoke } from "@tauri-apps/api/core";
import { beforeEach, describe, expect, test, vi } from "vitest";

import type { ComponentDto, NavIntent, RenderView, TemplateError, TemplateQuestion } from "../adapters/panelApi";
import contract from "../testing/fixtures/view-contract.json";
import { appComponent, component, hidingLabel, holdComponent, viewWith } from "../testing/views";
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
  invokeMock.mockRejectedValue("unknown");

  await usePanelStore.getState().press("a", "root/p0");

  expect(usePanelStore.getState().view).toBe(view);
  expect(usePanelStore.getState().error).toEqual({ failed: { what: "press", button: "a" }, reason: "unknown" });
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
  const error = { failed: { what: "press" as const, button: "a" }, reason: "unknown" };
  usePanelStore.setState({ view, error });
  invokeMock.mockResolvedValue(null);

  await usePanelStore.getState().press("a", "root/p0");

  expect(usePanelStore.getState().view).toBe(view);
  expect(usePanelStore.getState().error).toBe(error);
});

const broken: TemplateError = { name: "broken", message: "components `a` and `b` share a cell on page 0", original: null };
const launchers: TemplateError = { name: "launchers.json", message: "launchers.json is not valid", original: null };
const picked: TemplateError = { name: "picked", message: "page grid width", original: null };

test("showTemplateError keeps the error and dismissTemplateError clears it", () => {
  const view = viewWith([[component("a")]]);
  usePanelStore.setState({ view });

  usePanelStore.getState().showTemplateError(broken);

  expect(usePanelStore.getState().templateErrors).toEqual([broken]);
  // The panel keeps its template.
  expect(usePanelStore.getState().view).toBe(view);
  expect(invokeMock).not.toHaveBeenCalled();

  usePanelStore.getState().dismissTemplateError();

  expect(usePanelStore.getState().templateErrors).toEqual([]);
  expect(usePanelStore.getState().view).toBe(view);
});

test("the errors of the start wait in order, and dismissing one shows the next", () => {
  const { queueTemplateErrors, dismissTemplateError } = usePanelStore.getState();

  queueTemplateErrors([broken, launchers]);
  expect(usePanelStore.getState().templateErrors).toEqual([broken, launchers]);

  dismissTemplateError();
  expect(usePanelStore.getState().templateErrors).toEqual([launchers]);
  dismissTemplateError();
  expect(usePanelStore.getState().templateErrors).toEqual([]);
  // With none left, there is nothing to dismiss.
  dismissTemplateError();
  expect(usePanelStore.getState().templateErrors).toEqual([]);
});

test("an error of the tray takes the place of the one shown, and the rest still wait", () => {
  const { queueTemplateErrors, showTemplateError, dismissTemplateError } = usePanelStore.getState();
  queueTemplateErrors([broken, launchers]);

  showTemplateError(picked);
  expect(usePanelStore.getState().templateErrors).toEqual([picked, launchers]);

  dismissTemplateError();
  expect(usePanelStore.getState().templateErrors).toEqual([launchers]);
});

test("an error of the tray leaves none older of the same file waiting", () => {
  const { queueTemplateErrors, showTemplateError } = usePanelStore.getState();
  queueTemplateErrors([broken, launchers]);
  const again: TemplateError = { name: launchers.name, message: "launchers.json is not valid: line 3", original: null };

  // `Reload templates` with the file still wrong: one card, with what is wrong now.
  showTemplateError(again);

  expect(usePanelStore.getState().templateErrors).toEqual([again]);
});

test("the errors of the start wait behind one of the tray that came first", () => {
  const { queueTemplateErrors, showTemplateError } = usePanelStore.getState();
  showTemplateError(picked);

  queueTemplateErrors([]);
  expect(usePanelStore.getState().templateErrors).toEqual([picked]);
  queueTemplateErrors([broken, launchers]);
  expect(usePanelStore.getState().templateErrors).toEqual([picked, broken, launchers]);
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

  expect(invokeMock).toHaveBeenCalledWith("press", { componentId: "quit", viewKey: "root/p0", touch: true, confirmed: true });
  expect(usePanelStore.getState().quitPrompt).toBeNull();
});

/** The presses sent so far, as the window sends them. */
const presses = () => invokeMock.mock.calls.filter(([cmd]) => cmd === "press").map(([, args]) => args as Record<string, unknown>);

test("a Quit that is not enabled sends nothing and asks nothing", async () => {
  usePanelStore.setState({ view: viewWith([[component("a")]], { locked: true }) });
  const stopped = { ...appComponent("quit", "Quit", "quit"), enabled: false };

  for (const touch of [true, false]) await usePanelStore.getState().pressButton(stopped, "root/p0", touch);

  expect(presses()).toEqual([]);
  expect(usePanelStore.getState().quitPrompt).toBeNull();
});

test("only the answer of the question carries the mark", async () => {
  const view = viewWith([[component("a")]]);
  usePanelStore.setState({ view });
  invokeMock.mockResolvedValue(view);
  const { press, pressButton, confirmQuit, cancelQuit, releasePress } = usePanelStore.getState();
  const quit = appComponent("quit", "Quit", "quit");
  const every: ComponentDto[] = [
    component("a"),
    { ...component("a"), actionKind: "keys" },
    { ...component("a"), actionKind: "steps" },
    { ...component("a"), actionKind: "keys", repeats: true },
    holdComponent("a", "a", false),
    ...["toggle_lock", "toggle_mouse_guard", "switch_sidebar", "next_page", "open_folder", "back", "home", "launch"].map((action) =>
      appComponent("a", "a", action),
    ),
  ];
  // Every way a button is pressed, one that is not enabled and Quit too, with the question open or not.
  for (const quitPrompt of [null, { componentId: "quit", viewKey: "root/p0", touch: true }]) {
    for (const enabled of [true, false]) {
      for (const touch of [true, false]) {
        for (const gesture of [undefined, "longPress", "doubleTap", "down"] as const) {
          for (const button of [...every, quit]) {
            usePanelStore.setState({ quitPrompt });
            await pressButton({ ...button, enabled }, "root/p0", touch, gesture);
          }
        }
      }
    }
  }
  await press("quit", "root/p0");
  await releasePress("quit");
  // One that is cancelled leaves nothing for what comes after.
  await pressButton(quit, "root/p0", true);
  cancelQuit();
  await confirmQuit();
  await pressButton(component("a"), "root/p0", true);
  expect(presses().length).toBe(2 * 2 * 2 * 4 * every.length + 2);
  expect(presses().filter((args) => "confirmed" in args)).toEqual([]);

  // Its answer does, once.
  await pressButton(quit, "root/p0", true);
  await confirmQuit();
  await confirmQuit();
  await pressButton(component("a"), "root/p0", true);
  expect(presses().filter((args) => "confirmed" in args)).toEqual([
    { componentId: "quit", viewKey: "root/p0", touch: true, confirmed: true },
  ]);
});

test("confirming closes the prompt before the press answers", async () => {
  const view = viewWith([[component("a")]]);
  usePanelStore.setState({ view, quitPrompt: { componentId: "quit", viewKey: "root/p0", touch: false } });
  let answer!: (v: RenderView) => void;
  invokeMock.mockReturnValue(new Promise<RenderView>((resolve) => (answer = resolve)));

  const confirming = usePanelStore.getState().confirmQuit();
  // The press is on its way and the question is already gone.
  const { quitPrompt } = usePanelStore.getState();
  answer(view);
  await confirming;
  expect(invokeMock).toHaveBeenCalledWith("press", { componentId: "quit", viewKey: "root/p0", confirmed: true });
  expect(quitPrompt).toBeNull();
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

const raidAsked: TemplateQuestion = { id: 3, app: "Enshrouded", uses: "niebla/", onPanel: "niebla/", asked: "raid" };
const workAsked: TemplateQuestion = { ...raidAsked, id: 4, asked: "work" };

test("a question takes the place of the one before, and null takes it away with nothing sent", () => {
  const view = viewWith([[component("a")]]);
  usePanelStore.setState({ view });
  const { showQuestion } = usePanelStore.getState();

  showQuestion(raidAsked);
  expect(usePanelStore.getState().question).toEqual(raidAsked);
  showQuestion(workAsked);
  expect(usePanelStore.getState().question).toEqual(workAsked);
  showQuestion(null);
  expect(usePanelStore.getState().question).toBeNull();

  expect(usePanelStore.getState().view).toBe(view);
  expect(invokeMock).not.toHaveBeenCalled();
});

test("a question closes the quit dialog, which sends nothing, and null leaves it open", () => {
  const quitPrompt = { componentId: "quit", viewKey: "root/p0", touch: true };
  usePanelStore.setState({ view: viewWith([[component("a")]]), quitPrompt });

  // Nothing to ask, as when another application comes to the front.
  usePanelStore.getState().showQuestion(null);
  expect(usePanelStore.getState().quitPrompt).toEqual(quitPrompt);

  usePanelStore.getState().showQuestion(raidAsked);
  expect(usePanelStore.getState().quitPrompt).toBeNull();
  expect(usePanelStore.getState().question).toEqual(raidAsked);
  expect(invokeMock).not.toHaveBeenCalled();
});

test.each([true, false])("answering %s closes the question before it is sent, with its id", async (change) => {
  usePanelStore.setState({ view: viewWith([[component("a")]]) });
  usePanelStore.getState().showQuestion(raidAsked);
  let answer!: () => void;
  invokeMock.mockReturnValue(new Promise<void>((resolve) => (answer = resolve)));

  const answering = usePanelStore.getState().answerQuestion(change);
  expect(invokeMock.mock.calls).toEqual([["answer_template_question", { id: 3, change }]]);
  expect(usePanelStore.getState().question).toBeNull();

  // Another one that comes meanwhile is not the one answered.
  usePanelStore.getState().showQuestion(workAsked);
  answer();
  await answering;
  expect(usePanelStore.getState().question).toEqual(workAsked);
});

test("answering without a question sends nothing", async () => {
  await usePanelStore.getState().answerQuestion(true);
  expect(invokeMock).not.toHaveBeenCalled();
});

test("an answer that is refused leaves no error, and the question stays closed", async () => {
  const view = viewWith([[component("a")]]);
  usePanelStore.setState({ view });
  usePanelStore.getState().showQuestion(raidAsked);
  invokeMock.mockRejectedValue("poisoned lock");

  await usePanelStore.getState().answerQuestion(true);

  expect(invokeMock).toHaveBeenCalledTimes(1);
  expect(usePanelStore.getState().error).toBeNull();
  expect(usePanelStore.getState().question).toBeNull();
  expect(usePanelStore.getState().view).toBe(view);
});

type CallStep = { call: string; args: Record<string, unknown>; answer: RenderView };
type Sequence = { name: string; steps: (CallStep | { event: string })[] };

/** What a load asks for besides the view. */
const BROUGHT = ["template_images", "widget_looks"];

/** What the store holds: the view, its images, the drawings of its widgets and its errors, and what it does. Nothing it would deduce. */
const STATE_KEYS = [
  "answerQuestion",
  "cancelQuit",
  "confirmQuit",
  "dismissError",
  "dismissTemplateError",
  "error",
  "images",
  "load",
  "loadStill",
  "looks",
  "navigate",
  "press",
  "pressButton",
  "question",
  "queueTemplateErrors",
  "quitPrompt",
  "refresh",
  "refreshStill",
  "releasePress",
  "retell",
  "showPluginStopped",
  "showQuestion",
  "showTemplateError",
  "templateErrors",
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
      invokeMock.mockImplementation((cmd) => Promise.resolve(BROUGHT.includes(cmd) ? {} : step.answer));
      const { componentId, viewKey, intent } = step.args as { componentId: string; viewKey: string; intent: NavIntent };
      if (step.call === "render_state") await store.load();
      else if (step.call === "press") await store.press(componentId, viewKey);
      else if (step.call === "navigate") await store.navigate(intent);
      else throw new Error(`no store call for ${step.call}`);

      const sent = invokeMock.mock.calls.filter(([cmd]) => !BROUGHT.includes(cmd)).at(-1);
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
  expect(usePanelStore.getState().error).toEqual({ failed: { what: "press", button: "a" }, reason: "poisoned" });
});

test("refresh keeps the view on screen with its new values, without the images", async () => {
  const before = viewWith([[component("clock", "13:05")]]);
  const after = viewWith([[component("clock", "13:06")]]);
  const kept = { failed: { what: "press" as const, button: "a" }, reason: "kept" };
  usePanelStore.setState({ view: before, images: { t1i0: "data:image/png;base64,AA==" }, error: kept });
  invokeMock.mockResolvedValue(after);

  await usePanelStore.getState().refresh();

  // It says which template it shows: the view of another one is left aside.
  expect(invokeMock.mock.calls).toStrictEqual([["render_state", { shown: before.generation }]]);
  expect(usePanelStore.getState().view).toEqual(after);
  // The images and an error a press left stay.
  expect(usePanelStore.getState().images).toEqual({ t1i0: "data:image/png;base64,AA==" });
  expect(usePanelStore.getState().error).toBe(kept);
});

test("retell asks again once a page on its way has come, which may be in the language of before", async () => {
  const [english, spanish] = ["Volume up", "Subir volumen"].map((label) => viewWith([[component("volume_up", label)]]));
  let answer: (view: RenderView) => void = () => {};
  usePanelStore.setState({ view: english });
  invokeMock.mockImplementation((command) =>
    command === "navigate" ? new Promise((resolve) => (answer = resolve)) : Promise.resolve(spanish),
  );

  const moving = usePanelStore.getState().navigate({ kind: "nextPage" });
  const told = usePanelStore.getState().retell();
  await vi.waitFor(() => expect(usePanelStore.getState().view).toEqual(spanish));
  answer(english);
  await Promise.all([moving, told]);

  expect(usePanelStore.getState().view).toEqual(spanish);
});

test("retell asks again once the lift of a button that repeats is answered", async () => {
  const [english, spanish] = ["Volume up", "Subir volumen"].map((label) => viewWith([[component("volume_up", label)]]));
  let answer: (view: RenderView) => void = () => {};
  usePanelStore.setState({ view: english });
  invokeMock.mockImplementation((command) =>
    command === "release_press" ? new Promise((resolve) => (answer = resolve)) : Promise.resolve(spanish),
  );

  const lifted = usePanelStore.getState().releasePress("volume_up");
  await vi.waitFor(() => expect(invokeMock).toHaveBeenCalledWith("release_press", expect.anything()));
  const told = usePanelStore.getState().retell();
  await vi.waitFor(() => expect(usePanelStore.getState().view).toEqual(spanish));
  answer(english);
  await Promise.all([lifted, told]);

  expect(usePanelStore.getState().view).toEqual(spanish);
});

test("retell asks once when nothing is on its way, and an error stays", async () => {
  const error = { failed: { what: "page" as const }, reason: "gone" };
  const view = viewWith([[component("volume_up", "Volume up")]]);
  usePanelStore.setState({ view, error });
  invokeMock.mockResolvedValue(view);
  await usePanelStore.getState().retell();
  expect(invokeMock).toHaveBeenCalledTimes(1);
  expect(usePanelStore.getState().error).toEqual(error);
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

/** What the store says did not work after a press on `id` of `view` that Rust refuses. */
async function failedAfter(view: RenderView, id: string) {
  usePanelStore.setState({ view, error: null });
  invokeMock.mockRejectedValue("why");
  await usePanelStore.getState().press(id, view.view.key);
  return usePanelStore.getState().error?.failed;
}

/** A press that did not work, on the button called `button`. */
const pressOn = (button: string) => ({ what: "press", button });

test("the error names the key by the label seen on it, or by the template's name for it", async () => {
  const page = [
    component("music", "Música"),
    component("bare", null),
    component("blank", " "),
    hidingLabel(component("icon_only", "Mute")),
  ];
  const sidebar = [appComponent("lock", "Bloquear", "toggle_lock"), appComponent("side", "Switch side", "switch_sidebar", 1)];
  const view = viewWith([page], { sidebar });

  expect(await failedAfter(view, "music")).toEqual(pressOn("Música"));
  expect(await failedAfter(view, "bare")).toEqual(pressOn("bare"));
  expect(await failedAfter(view, "blank")).toEqual(pressOn("blank"));
  expect(await failedAfter(view, "icon_only")).toEqual(pressOn("Mute"));
  expect(await failedAfter(view, "side")).toEqual(pressOn("Switch side"));
  // The lock too, locked or not: its label is the template's.
  expect(await failedAfter(view, "lock")).toEqual(pressOn("Bloquear"));
  expect(await failedAfter({ ...view, locked: true }, "lock")).toEqual(pressOn("Bloquear"));
  // Not on the view any more: only its id is left.
  expect(await failedAfter(view, "gone")).toEqual(pressOn("gone"));
});

test("the error keeps the label the key had when it was pressed", async () => {
  const view = viewWith([[component("clock", "13:05")]]);
  usePanelStore.setState({ view });
  let reject: (reason: string) => void = () => {};
  invokeMock.mockReturnValue(new Promise((_, no) => (reject = no)));

  const pressed = usePanelStore.getState().press("clock", "root/p0");
  usePanelStore.setState({ view: viewWith([[component("clock", "13:06")]]) });
  reject("why");
  await pressed;

  expect(usePanelStore.getState().error?.failed).toEqual(pressOn("13:05"));
});

test("a change of page and a load that fail say so", async () => {
  const view = viewWith([[component("a")]]);
  usePanelStore.setState({ view });
  invokeMock.mockRejectedValue("why");

  await usePanelStore.getState().navigate({ kind: "nextPage" });
  expect(usePanelStore.getState().error).toEqual({ failed: { what: "page" }, reason: "why" });

  await usePanelStore.getState().load();
  expect(usePanelStore.getState().error).toEqual({ failed: { what: "load" }, reason: "why" });

  usePanelStore.setState({ error: null });
  await usePanelStore.getState().refresh();
  expect(usePanelStore.getState().error).toEqual({ failed: { what: "load" }, reason: "why" });
  expect(usePanelStore.getState().view).toBe(view);
});

test("lifting off the key that failed keeps the error, and the next press that works clears it", async () => {
  const view = viewWith([[component("zoom", "Zoom"), component("b")]]);
  usePanelStore.setState({ view });
  invokeMock.mockImplementation((command, args) =>
    command === "press" && (args as { componentId: string }).componentId === "zoom"
      ? Promise.reject("why")
      : Promise.resolve(view),
  );

  const down = usePanelStore.getState().press("zoom", "root/p0", true, "down");
  await usePanelStore.getState().releasePress("zoom");
  await down;
  expect(invokeMock).toHaveBeenCalledWith("release_press", { componentId: "zoom" });
  expect(usePanelStore.getState().error?.failed).toEqual(pressOn("Zoom"));

  await usePanelStore.getState().press("b", "root/p0");
  expect(usePanelStore.getState().error).toBeNull();
});

test("a change of page that works clears the error, and so does dismissError", async () => {
  const view = viewWith([[component("a")]]);
  const error = { failed: { what: "press" as const, button: "a" }, reason: "why" };
  invokeMock.mockResolvedValue(view);

  usePanelStore.setState({ view, error });
  await usePanelStore.getState().navigate({ kind: "nextPage" });
  expect(usePanelStore.getState().error).toBeNull();

  usePanelStore.setState({ view, error });
  usePanelStore.getState().dismissError();
  expect(usePanelStore.getState().error).toBeNull();
  expect(usePanelStore.getState().view).toBe(view);
});

/** What `loadStill` and `refreshStill` keep of `view`: the same, standing still. */
const still = (view: RenderView): RenderView => ({ ...view, motion: "reduced", transition: "none" });

const PNG = "data:image/png;base64,AA==";
const GIF = "data:image/gif;base64,AA==";

/** The drawings of two widgets, and what is not one. */
const LOOKS = { "performance-meter/radar": "<svg id='radar'/>", "performance-meter/bar": "<svg id='bar'/>" };

/** The backend with `view`, no images, and `looks` as the drawings, or a refusal of them. */
function withLooks(view: RenderView, looks: unknown) {
  invokeMock.mockImplementation((command) => {
    if (command === "widget_looks") return looks instanceof Error ? Promise.reject(looks.message) : Promise.resolve(looks);
    return Promise.resolve(command === "template_images" ? {} : view);
  });
}
const timesAsked = (cmd: string) => invokeMock.mock.calls.filter(([command]) => command === cmd).length;

test.each(["load", "loadStill"] as const)("%s brings the drawings of the widgets with the view, and a reading does not", async (ask) => {
  const view = viewWith([[component("cpu", "CPU")]]);
  withLooks(view, LOOKS);
  await usePanelStore.getState()[ask]();
  expect(usePanelStore.getState()).toMatchObject({ looks: LOOKS });
  expect(timesAsked("widget_looks")).toBe(1);

  await usePanelStore.getState().refresh();
  await usePanelStore.getState().refreshStill();
  expect(timesAsked("render_state")).toBe(3);
  expect(timesAsked("widget_looks")).toBe(1);
  expect(usePanelStore.getState()).toMatchObject({ looks: LOOKS });
});

test.each([
  ["cannot be read", new Error("poisoned lock"), {}],
  ["are not a table", "nothing", {}],
  ["have one that is no text", { ...LOOKS, "performance-meter/gauge": 7 }, LOOKS],
])("the panel loads all the same when the drawings %s", async (_, sent, kept) => {
  const view = viewWith([[component("cpu", "CPU")]]);
  withLooks(view, sent);
  await usePanelStore.getState().load();
  const { view: shown, error } = usePanelStore.getState();
  expect([shown, error]).toEqual([view, null]);
  expect(timesAsked("widget_looks")).toBe(1);
  expect(usePanelStore.getState()).toMatchObject({ looks: kept });
});

test("loadStill keeps the view standing still, with the images that may be painted", async () => {
  const view = viewWith([[component("a")], [component("b")]], { at: 1, transition: "next", motion: "always" });
  const images = { t1i0: GIF, "t1i0-still": PNG, t1i1: "https://example.com/a.png", t1i2: "javascript:alert(1)" };
  invokeMock.mockImplementation((command) => Promise.resolve(command === "template_images" ? images : view));

  await usePanelStore.getState().loadStill();

  expect(invokeMock.mock.calls.map(([command]) => command).sort()).toEqual(["render_state", "template_images", "widget_looks"]);
  expect(usePanelStore.getState().view).toEqual(still(view));
  expect(usePanelStore.getState().images).toEqual({ t1i0: GIF, "t1i0-still": PNG });
  expect(usePanelStore.getState().error).toBeNull();
});

test.each(["render_state", "template_images"])("loadStill changes nothing when %s fails", async (failing) => {
  const before = { view: viewWith([[component("a")]]), images: { t1i0: PNG }, error: null };
  usePanelStore.setState(before);
  const next = { ...viewWith([[component("b")]]), generation: 2 };
  invokeMock.mockImplementation((command) => {
    if (command === failing) return Promise.reject("poisoned lock");
    return Promise.resolve(command === "template_images" ? { t2i0: GIF } : next);
  });

  await usePanelStore.getState().loadStill();

  expect(invokeMock).toHaveBeenCalledWith(failing);
  const { view, images, error } = usePanelStore.getState();
  expect(view).toBe(before.view);
  expect(images).toBe(before.images);
  expect(error).toBeNull();
});

test("refreshStill keeps the view of any page or template standing still, without the images", async () => {
  const images = { t1i0: PNG };
  usePanelStore.setState({ view: still(viewWith([[component("clock", "13:05")], [component("b")]])), images });

  // Where `refresh` would drop it: another page of another template.
  const other = {
    ...viewWith([[component("clock", "13:06")], [component("b")]], { at: 1, transition: "next", motion: "system" }),
    generation: 2,
  };
  invokeMock.mockResolvedValue(other);
  await usePanelStore.getState().refreshStill();

  expect(invokeMock.mock.calls).toStrictEqual([["render_state"]]);
  expect(usePanelStore.getState().view).toEqual(still(other));
  expect(usePanelStore.getState().images).toBe(images);
});

test("a failed refreshStill changes nothing", async () => {
  const view = still(viewWith([[component("a")]]));
  usePanelStore.setState({ view });
  invokeMock.mockRejectedValue("poisoned lock");

  await usePanelStore.getState().refreshStill();

  expect(invokeMock).toHaveBeenCalledWith("render_state");
  expect(usePanelStore.getState().view).toBe(view);
  expect(usePanelStore.getState().error).toBeNull();
});

/** The backend answers the images at once and holds every view: calling the `i`-th of the list answers the `i`-th asked for. */
function heldViews(images: () => Record<string, string>) {
  const held: ((view: RenderView) => void)[] = [];
  invokeMock.mockImplementation((command) =>
    command === "widget_looks"
      ? Promise.resolve({})
      : command === "template_images"
        ? Promise.resolve(images())
        : new Promise((resolve) => held.push(resolve)),
  );
  return held;
}

/** Until the backend was asked for `count` views. */
const asked = (held: unknown[], count: number) => vi.waitFor(() => expect(held).toHaveLength(count));

test.each(["loadStill", "refreshStill"] as const)("of two %s that cross, the last one asked for stays", async (ask) => {
  const [first, last] = [viewWith([[component("first")]]), viewWith([[component("last")]])];
  const held = heldViews(() => ({}));
  const one = usePanelStore.getState()[ask]();
  await asked(held, 1);
  const two = usePanelStore.getState()[ask]();
  await asked(held, 2);

  held[1](last);
  await two;
  expect(usePanelStore.getState().view).toEqual(still(last));
  held[0](first);
  await one;
  expect(usePanelStore.getState().view).toEqual(still(last));
});

test("a loadStill that fails does not take away the one before it, which comes later", async () => {
  const first = viewWith([[component("first")]]);
  const held: { resolve: (view: RenderView) => void; reject: (reason: string) => void }[] = [];
  invokeMock.mockImplementation((command) =>
    command === "widget_looks"
      ? Promise.resolve({})
      : command === "template_images"
        ? Promise.resolve({ t1i0: PNG })
        : new Promise((resolve, reject) => held.push({ resolve, reject })),
  );
  const one = usePanelStore.getState().loadStill();
  await asked(held, 1);
  const two = usePanelStore.getState().loadStill();
  await asked(held, 2);

  held[1].reject("poisoned lock");
  await two;
  held[0].resolve(first);
  await one;

  expect(usePanelStore.getState().view).toEqual(still(first));
  expect(usePanelStore.getState().images).toEqual({ t1i0: PNG });
});

test("a new reading that overtakes a new template keeps the view of the one and the images of the other", async () => {
  const template = { ...viewWith([[component("clock", "13:05")]]), generation: 2 };
  const reading = { ...viewWith([[component("clock", "13:06")]]), generation: 2 };
  usePanelStore.setState({ view: still(viewWith([[component("a")]])), images: { t1i0: PNG } });
  const held = heldViews(() => ({ t2i0: GIF }));
  const loading = usePanelStore.getState().loadStill();
  await asked(held, 1);
  const refreshing = usePanelStore.getState().refreshStill();
  await asked(held, 2);

  held[1](reading);
  await refreshing;
  held[0](template);
  await loading;

  expect(usePanelStore.getState().view).toEqual(still(reading));
  expect(usePanelStore.getState().images).toEqual({ t2i0: GIF });
});

// --- Answers that come late ---

/**
 * A Rust with a lock, that does and answers each thing when it is told: what it answers is what there was as it did
 * it. `rest` does and answers in order all that is left, and what is asked because of it.
 */
function slowRust(locked: boolean) {
  const quit = (enabled: boolean): ComponentDto => ({ ...appComponent("quit", "Quit", "quit", 1), enabled });
  const viewNow = () => viewWith([[component("a")]], { locked, sidebar: [appComponent("lock", "Lock", "toggle_lock"), quit(!locked)] });
  type Asked = { cmd: string; done: RenderView | null; do: () => void; answer: () => void; fail: () => void };
  const asked: Asked[] = [];
  invokeMock.mockImplementation(
    (cmd: string, args?: unknown) =>
      new Promise((resolve, reject) => {
        const one: Asked = {
          cmd,
          done: null,
          do: () => {
            if (cmd === "press" && (args as { componentId: string }).componentId === "lock") locked = !locked;
            one.done = viewNow();
          },
          answer: () => resolve(one.done),
          fail: () => reject("no"),
        };
        asked.push(one);
      }),
  );
  usePanelStore.setState({ view: viewNow() });
  /** Time for what was answered to be taken. */
  const taken = () => new Promise((done) => setTimeout(done, 0));
  return {
    asked,
    taken,
    async rest() {
      for (let at = 0; at < asked.length; at += 1) {
        expect(at, "it does not go on asking for ever").toBeLessThan(20);
        if (asked[at].done === null) asked[at].do();
        asked[at].answer();
        await taken();
      }
    },
  };
}
const tapLock = () => usePanelStore.getState().press("lock", "root/p0");
const isLocked = () => usePanelStore.getState().view?.locked;
const quitNow = () => usePanelStore.getState().view?.sidebar.find(({ id }) => id === "quit");

test("the view of before a tap, that comes after its answer, does not undo it", async () => {
  const { asked, taken, rest } = slowRust(true);
  void usePanelStore.getState().refresh();
  asked[0].do();
  void tapLock();
  asked[1].do();
  asked[1].answer();
  await taken();
  expect(isLocked()).toBe(false);
  asked[0].answer();
  await taken();
  // Not for a moment: Quit would be of no use, and nobody would be told of it.
  expect(isLocked()).toBe(false);
  expect(quitNow()?.enabled).toBe(true);
  await rest();
  expect(isLocked()).toBe(false);
});

test("of two taps the answer to the first, that comes last, does not undo the second", async () => {
  const { asked, taken, rest } = slowRust(true);
  void tapLock();
  void tapLock();
  asked[0].do();
  asked[1].do();
  asked[1].answer();
  await taken();
  asked[0].answer();
  await taken();
  await rest();
  expect(isLocked(), "off and on again").toBe(true);
});

// Rust does each thing apart: what is asked last may be done first.
test.each<[string, [number, number]]>([
  ["and is answered last", [0, 1]],
  ["and is answered first", [1, 0]],
])("a view asked after a tap may be read before it, %s, and the panel ends as Rust has it", async (_, order) => {
  const { asked, taken, rest } = slowRust(true);
  void tapLock();
  void usePanelStore.getState().refresh();
  asked[1].do();
  asked[0].do();
  for (const at of order) {
    asked[at].answer();
    await taken();
  }
  await rest();
  expect(isLocked()).toBe(false);
  expect(quitNow()?.enabled).toBe(true);
});

test("one that fails does not hold back the one before it", async () => {
  const { asked, taken, rest } = slowRust(true);
  void tapLock();
  void usePanelStore.getState().refresh();
  asked[0].do();
  asked[1].fail();
  await taken();
  asked[0].answer();
  await taken();
  await rest();
  expect(isLocked()).toBe(false);
});

test("a tap on a Quit that is not enabled asks for the view, and still neither quits nor asks", async () => {
  const { asked, rest } = slowRust(false);
  // What is drawn is of before: the lock has been let go, and nobody said so.
  const old = viewWith([[component("a")]], { locked: true });
  const stopped = { ...appComponent("quit", "Quit", "quit", 1), enabled: false };
  usePanelStore.setState({ view: { ...old, sidebar: [stopped] } });
  await Promise.race([usePanelStore.getState().pressButton(stopped, "root/p0", true), new Promise((done) => setTimeout(done, 20))]);
  expect(asked.map(({ cmd }) => cmd)).toEqual(["render_state"]);
  await rest();
  expect(quitNow()?.enabled, "the next tap asks").toBe(true);
  expect(usePanelStore.getState().quitPrompt).toBeNull();
  expect(presses()).toEqual([]);
});

describe("a plugin that stopped", () => {
  const METER = { name: "Performance Meter", reason: "It failed three times in a row." };
  const told = { failed: { what: "plugin", name: METER.name }, reason: METER.reason };

  // Rust says it once: what works after it says nothing of it.
  test("is told until it is tapped, whatever works meanwhile", async () => {
    const view = viewWith([[component("a")]]);
    usePanelStore.setState({ view, error: null });
    invokeMock.mockImplementation((command: string) =>
      Promise.resolve(command === "template_images" || command === "widget_looks" ? {} : view),
    );
    const store = usePanelStore.getState();
    store.showPluginStopped(METER);
    await store.press("a", view.view.key);
    await store.navigate({ kind: "next" } as unknown as Parameters<typeof store.navigate>[0]);
    await store.refresh();
    await store.load();
    expect(usePanelStore.getState().error).toEqual(told);
    store.dismissError();
    expect(usePanelStore.getState().error).toBeNull();
  });

  test("takes the place of what failed before, and one that comes as a press is on its way stays", async () => {
    const view = viewWith([[component("a")]]);
    usePanelStore.setState({ view, error: { failed: { what: "page" }, reason: "x" } });
    let answer!: (view: RenderView) => void;
    invokeMock.mockReturnValue(new Promise<RenderView>((resolve) => (answer = resolve)));
    const store = usePanelStore.getState();
    const pressing = store.press("a", view.view.key);
    store.showPluginStopped(METER);
    answer(view);
    await pressing;
    expect(usePanelStore.getState().error).toEqual(told);
  });
});
