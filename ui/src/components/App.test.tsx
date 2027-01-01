import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { act, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { Profiler } from "react";
import { afterEach, beforeEach, describe, expect, test, vi } from "vitest";

import type { Application, Reason, RenderView, TemplateError, TemplateList, TemplateQuestion } from "../adapters/panelApi";
import { usePanelStore } from "../store/panelStore";
import { named } from "../testing/templates";
import { appComponent, component, viewWith } from "../testing/views";
import { App } from "./App";
import { asRead, saying } from "../testing/saying";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn() }));

const invokeMock = vi.mocked(invoke);
const listenMock = vi.mocked(listen);

/** The `unlisten` every subscription resolves to. */
let unlisten = vi.fn();
/** The handlers of each event the app listens to, by event name. */
let handlers: Record<string, ((event: { event: string; id: number; payload: unknown }) => void)[]> = {};

/** Fires `event` with `payload` at every handler it has, as Rust does. */
function emit(event: string, payload: unknown = null) {
  for (const handler of handlers[event] ?? []) handler({ event, id: 1, payload });
}

const volumeUp = component("volume_up", "Volume up");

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
    (handlers[event] ??= []).push(handler as (typeof handlers)[string][number]);
    return Promise.resolve(unlisten);
  });
  usePanelStore.setState(usePanelStore.getInitialState(), true);
});

afterEach(() => {
  window.history.replaceState(null, "", "/");
  document.documentElement.lang = "en";
});

test("renders the buttons of the current page", async () => {
  backend(viewWith([[volumeUp]]));
  render(<App />);
  expect(await screen.findByRole("button", { name: "Volume up" })).toBeTruthy();
});

test("pressing a button calls press with its id", async () => {
  backend(viewWith([[volumeUp]]));
  render(<App />);
  await userEvent.click(await screen.findByRole("button", { name: "Volume up" }));
  expect(invokeMock).toHaveBeenCalledWith("press", { componentId: "volume_up", viewKey: "root/p0" });
});

test("falls back to the id when there is no label", async () => {
  backend(viewWith([[component("volume_up", null)]]));
  render(<App />);
  expect(await screen.findByRole("button", { name: "volume_up" })).toBeTruthy();
});

test("shows the error when press fails", async () => {
  backend(viewWith([[volumeUp]]), () => Promise.reject("unknown"));
  render(<App />);
  await userEvent.click(await screen.findByRole("button", { name: "Volume up" }));
  const alert = await screen.findByRole("alert");
  expect([...alert.children].map((line) => line.textContent)).toEqual(['"Volume up" did not work', "unknown"]);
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
  backend(viewWith([[volumeUp], [component("browser", "Browser")]], { at: 1 }));
  render(<App />);
  expect(await screen.findByRole("button", { name: "Browser" })).toBeTruthy();
  expect(screen.queryByRole("button", { name: "Volume up" })).toBeNull();
});

test("reloads the view when the panel changes", async () => {
  backend(viewWith([[volumeUp]]));
  render(<App />);
  await screen.findByRole("button", { name: "Volume up" });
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
  backend(viewWith([[volumeUp]]));
  render(<App />);
  await screen.findByRole("button", { name: "Volume up" });
  // Only for what is told to this window: the rest is for Plinth settings.
  expect(listenMock).toHaveBeenCalledWith("template-error", expect.any(Function), { target: "main" });

  const message = "components `a` and `b` share a cell on page 0";
  await act(async () => emit("template-error", { name: "broken", message, original: null }));

  const alert = await screen.findByRole("alert");
  expect(alert.textContent).toContain("broken did not load");
  expect(alert.textContent).toContain("components a and b share a cell on page 0");
  // The panel keeps its template, and is not asked for it again.
  expect(screen.getByRole("button", { name: "Volume up" })).toBeTruthy();
  expect(invokeMock.mock.calls.filter(([command]) => command === "render_state")).toHaveLength(1);

  await userEvent.click(screen.getByRole("button", { name: "Close" }));
  expect(screen.queryByRole("alert")).toBeNull();
});

const broken: TemplateError = { name: "broken", message: "components `a` and `b` share a cell on page main", original: null };
const launchers: TemplateError = {
  name: "launchers.json",
  message: "launchers.json is not valid: expected value at line 1 column 1. No launcher is shown",
  original: null,
};

/** The backend starts with `errors` to tell, given by `startup_errors`. */
function startsWith(errors: TemplateError[] | Promise<TemplateError[]>) {
  invokeMock.mockImplementation((command: string) => {
    if (command === "render_state") return Promise.resolve(viewWith([[volumeUp]]));
    if (command === "startup_errors") return Promise.resolve(errors);
    return Promise.reject(new Error(`unexpected command ${command}`));
  });
}

/** How many times the app asked for the errors of the start. */
const timesAsked = () => invokeMock.mock.calls.filter(([command]) => command === "startup_errors").length;

/** The only card on screen is the one of `error`. */
function expectCard(error: TemplateError) {
  const alert = screen.getByRole("alert");
  expect(alert.textContent).toContain(`${error.name} did not load`);
  expect(alert.textContent).toContain(asRead(error.message));
}

const close = () => userEvent.click(screen.getByRole("button", { name: "Close" }));

test("tells on start what did not load, one card after another", async () => {
  startsWith([broken, launchers]);
  render(<App />);

  await screen.findByRole("alert");
  expectCard(broken);
  expect(screen.getByRole("button", { name: "Volume up" })).toBeTruthy();

  await close();
  expectCard(launchers);
  await close();
  expect(screen.queryByRole("alert")).toBeNull();
  // Asked once, as the panel starts.
  expect(timesAsked()).toBe(1);
});

test("shows no card when everything loaded on start", async () => {
  startsWith([]);
  render(<App />);
  await screen.findByRole("button", { name: "Volume up" });
  await act(async () => {});
  expect(timesAsked()).toBe(1);
  expect(screen.queryByRole("alert")).toBeNull();
});

test("a template picked in the tray takes the card on screen, and the next one still waits", async () => {
  startsWith([broken, launchers]);
  render(<App />);
  await screen.findByRole("alert");
  const picked = { name: "picked", message: "page grid width", original: null };

  await act(async () => emit("template-error", picked));

  expectCard(picked);
  expect(screen.getByRole("alert").textContent).not.toContain("broken");
  await close();
  expectCard(launchers);
  await close();
  expect(screen.queryByRole("alert")).toBeNull();
});

test("what did not load on start waits behind a template picked before Rust answered", async () => {
  let answer: (errors: TemplateError[]) => void = () => {};
  startsWith(new Promise((resolve) => (answer = resolve)));
  render(<App />);
  await screen.findByRole("button", { name: "Volume up" });
  const picked = { name: "picked", message: "page grid width", original: null };
  await act(async () => emit("template-error", picked));

  await act(async () => answer([broken]));

  expectCard(picked);
  await close();
  expectCard(broken);
});

const raidAsked: TemplateQuestion = { id: 3, app: "Enshrouded", uses: "niebla/", onPanel: "niebla/", asked: "raid" };

/** The panel on `view`, with `waiting` as the question there is when it loads. */
function backendAsking(waiting: TemplateQuestion | null, view: RenderView) {
  backend(view);
  const answer = invokeMock.getMockImplementation()!;
  invokeMock.mockImplementation((command, args, options) => {
    if (command === "template_question") return Promise.resolve(waiting);
    if (command === "answer_template_question") return Promise.resolve(null);
    return answer(command, args, options);
  });
}

/** The answers sent to Rust so far. */
const answers = () => invokeMock.mock.calls.filter(([command]) => command === "answer_template_question");

test("a question that was waiting when the panel loads is asked, and its answer sent once", async () => {
  backendAsking(raidAsked, viewWith([[volumeUp]]));
  render(<App />);
  expect(await screen.findByRole("alertdialog", { name: "Change to `raid`?" })).toBeTruthy();
  expect(answers()).toEqual([]);

  await userEvent.click(screen.getByRole("button", { name: "Change" }));
  expect(answers()).toEqual([["answer_template_question", { id: 3, change: true }]]);
  expect(screen.queryByRole("alertdialog")).toBeNull();
});

test("what was asked before the panel was listening gives way to what has come since", async () => {
  backendAsking(null, viewWith([[volumeUp]]));
  const answered = invokeMock.getMockImplementation()!;
  let late: (question: typeof raidAsked) => void = () => {};
  invokeMock.mockImplementation((command, ...args) =>
    command === "template_question" ? new Promise((resolve) => (late = resolve)) : answered(command, ...args),
  );
  render(<App />);
  await screen.findByRole("button", { name: "Volume up" });
  await act(async () => emit("template-question", null));
  await act(async () => late(raidAsked));
  expect(screen.queryByRole("alertdialog")).toBeNull();
});

test("a question that comes later is asked over the panel, in place of Quit, until null", async () => {
  backendAsking(null, viewWith([[volumeUp]], { sidebar: [appComponent("quit", "Quit", "quit")] }));
  render(<App />);
  await userEvent.click(await screen.findByRole("button", { name: "Quit" }));
  expect(screen.getByRole("alertdialog", { name: "Quit Plinth?" })).toBeTruthy();

  await act(async () => emit("template-question", raidAsked));
  // One at a time.
  expect(screen.getAllByRole("alertdialog")).toEqual([screen.getByRole("alertdialog", { name: "Change to `raid`?" })]);

  // The panel is asked for again while the question waits: it stays.
  await act(async () => emit("panel-changed"));
  expect(screen.getByRole("alertdialog", { name: "Change to `raid`?" })).toBeTruthy();

  await act(async () => emit("template-question", null));
  expect(screen.queryByRole("alertdialog")).toBeNull();
  expect(answers()).toEqual([]);
  expect(invokeMock.mock.calls.filter(([command]) => command === "press")).toEqual([]);
});

/** The panel on `view`, in a Plinth whose language is `tag`, chosen among English and Spanish. */
function backendSpeaking(tag: string, view: RenderView) {
  backend(view);
  const answer = invokeMock.getMockImplementation()!;
  const offered = [
    { tag: "en", name: "English" },
    { tag: "es", name: "Español" },
  ];
  invokeMock.mockImplementation((command, ...rest) =>
    command === "language_settings" ? Promise.resolve({ chosen: tag, system: "en", offered }) : answer(command, ...rest),
  );
}

/** The panel with a button that asks to quit. */
const withQuit = viewWith([[volumeUp]], { sidebar: [appComponent("quit", "Quit", "quit")] });

test("a page opened in Spanish is drawn in it in its first render, and never in English", async () => {
  window.history.replaceState(null, "", "/?lang=es");
  backendSpeaking("es", withQuit);
  // The question is there from the start, so the first render has something to say.
  usePanelStore.setState({ view: withQuit, quitPrompt: { componentId: "quit", viewKey: withQuit.view.key, touch: false } });
  /** What was on the page each time React had drawn it, before any effect. */
  const drawn: string[] = [];
  const { container } = render(<div />);
  render(
    <Profiler id="app" onRender={() => drawn.push(container.textContent)}>
      <App />
    </Profiler>,
    { container },
  );
  expect(drawn[0]).toContain("¿Salir de Plinth?");
  expect(drawn[0]).toContain("Cancelar");

  await userEvent.click(await screen.findByRole("button", { name: "Quit" }));
  expect(await screen.findByRole("alertdialog", { name: "¿Salir de Plinth?" })).toBeTruthy();
  expect(screen.getByRole("button", { name: "Salir" })).toBeTruthy();
  expect(drawn.filter((text) => /Quit Plinth\?|Cancel(?!ar)/.test(text))).toEqual([]);
});

test("another language changes what is on screen, and takes nothing away", async () => {
  backendSpeaking("en", withQuit);
  render(<App />);
  await userEvent.click(await screen.findByRole("button", { name: "Quit" }));
  const dialog = screen.getByRole("alertdialog", { name: "Quit Plinth?" });
  const button = screen.getByRole("button", { name: "Volume up" });

  backendSpeaking("es", withQuit);
  await act(async () => emit("language-changed", "es"));

  expect(await screen.findByRole("alertdialog", { name: "¿Salir de Plinth?" })).toBe(dialog);
  expect(screen.getByRole("button", { name: "Salir" })).toBeTruthy();
  // The panel is the same one, not another drawn in its place.
  expect(screen.getByRole("button", { name: "Volume up" })).toBe(button);
  expect(invokeMock.mock.calls.filter(([command]) => command === "press")).toEqual([]);

  backendSpeaking("en", withQuit);
  await act(async () => emit("language-changed", "en"));
  expect(await screen.findByRole("alertdialog", { name: "Quit Plinth?" })).toBe(dialog);
});

test("a language that changed while the window opened is taken once it listens", async () => {
  window.history.replaceState(null, "", "/?lang=en");
  backendSpeaking("es", withQuit);
  render(<App />);
  await userEvent.click(await screen.findByRole("button", { name: "Quit" }));
  expect(await screen.findByRole("alertdialog", { name: "¿Salir de Plinth?" })).toBeTruthy();
  expect(document.documentElement.lang).toBe("es");
});

test("the page says the language it is in, and starts in it if it is loaded again", async () => {
  window.history.replaceState(null, "", "/?lang=en#settings");
  backendSpeaking("en", withQuit);
  render(<App />);
  await act(async () => emit("language-changed", "es"));

  expect(document.documentElement.lang).toBe("es");
  expect(`${window.location.search}${window.location.hash}`).toBe("?lang=es#settings");

  // One it does not know changes nothing.
  await act(async () => emit("language-changed", "tlh"));
  expect(document.documentElement.lang).toBe("es");
  expect(window.location.search).toBe("?lang=es");
});

test("a notice on screen stays as it came out in another language", async () => {
  backend(viewWith([[volumeUp]]), () => Promise.reject("unknown"));
  render(<App />);
  await userEvent.click(await screen.findByRole("button", { name: "Volume up" }));
  const said = (await screen.findByRole("alert")).textContent;
  expect(said).toContain('"Volume up" did not work');
  expect(listenMock).toHaveBeenCalledWith("language-changed", expect.any(Function));

  // What Rust tells, in its order: the buttons come in the new language, and the notice stays.
  backendSpeaking("es", viewWith([[{ ...volumeUp, label: "Subir volumen" }]]));
  await act(async () => emit("language-changed", "es"));
  await act(async () => emit("panel-changed", "language"));
  await act(async () => emit("settings-changed", null));

  expect(screen.getByRole("button", { name: "Subir volumen" })).toBeTruthy();
  expect(screen.getByRole("alert").textContent).toBe(said);
});

test("the card of a template that did not load stays whole as it came out in another language", async () => {
  backend(viewWith([[volumeUp]]));
  render(<App />);
  await screen.findByRole("button", { name: "Volume up" });
  await act(async () => emit("template-error", { name: "broken", message: "no pages", original: null }));
  // The title and the reason share a block beside Close, so its lines are no longer its children.
  const lines = () => [...screen.getByRole("alert").querySelectorAll("p, button")].map((line) => line.textContent);
  const came = lines();
  expect(came).toContain("Close");

  await act(async () => emit("language-changed", "es"));
  expect(lines()).toEqual(came);

  // The next one is in the new language, its button too.
  await userEvent.click(screen.getByRole("button", { name: "Close" }));
  await act(async () => emit("template-error", { name: "broken", message: "no pages", original: null }));
  expect(lines()).toEqual(["broken no se cargó", "no pages", "Cerrar"]);
});

test("the card has the original in English under a reason in another language, and keeps it", async () => {
  window.history.replaceState(null, "", "/?lang=es");
  backendSpeaking("es", viewWith([[volumeUp]]));
  render(<App />);
  await screen.findByRole("button", { name: "Volume up" });
  const told: TemplateError = { name: "raid", message: "falta `id` en `/pages/0`", original: "missing `id`" };
  await act(async () => emit("template-error", told));

  const card = screen.getByRole("alert");
  const original = card.querySelector('[lang="en"]');
  expect(original?.textContent).toBe("missing id");
  // Only the original is in English, and it comes after the reason.
  const reason = screen.getByText(saying("falta id en /pages/0"));
  expect(reason.closest("[lang]")?.getAttribute("lang")).toBe("es");
  expect(reason.compareDocumentPosition(original!) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
  const came = card.textContent;
  expect(came).toBe("raid no se cargófalta id en /pages/0missing idCerrar");
  // It takes no focus: the panel never does.
  expect(card.contains(document.activeElement)).toBe(false);

  await act(async () => emit("language-changed", "en"));
  expect(document.documentElement.lang).toBe("en");
  expect(screen.getByRole("alert").textContent).toBe(came);

  // The next one is in English, and is said once.
  await userEvent.click(screen.getByRole("button", { name: "Cerrar" }));
  await act(async () => emit("template-error", { name: "raid", message: "missing `id`", original: null }));
  expect(screen.getByRole("alert").textContent).toBe("raid did not loadmissing idClose");
  expect(screen.getByRole("alert").querySelector("[lang]")).toBeNull();
});

test("the next notice after a change of language is in the new one", async () => {
  let reason = "first";
  const refuse = () => Promise.reject(reason);
  backend(viewWith([[volumeUp]]), refuse);
  render(<App />);
  const button = await screen.findByRole("button", { name: "Volume up" });
  await userEvent.click(button);
  expect((await screen.findByRole("alert")).textContent).toContain('"Volume up" did not work');

  await act(async () => emit("language-changed", "es"));
  reason = "second";
  await userEvent.click(button);

  // The strip of before is still there when the new one comes, in its place.
  const lines = () => [...screen.getByRole("alert").children].map((line) => line.textContent);
  await waitFor(() => expect(lines()).toEqual(["«Volume up» no funcionó", "second"]));
});

describe("a plugin that stopped", () => {
  const METER = { name: "Performance Meter", reason: "It failed three times in a row." };
  const LINES = ["Plinth turned off Performance Meter", METER.reason];
  const lines = () => [...(screen.queryByRole("alert")?.children ?? [])].map((line) => line.textContent);

  /** Rust with the stops of `untold`, which it gives once, as it does: a test adds to them what stops later. */
  function stops(untold: (typeof METER)[]) {
    invokeMock.mockImplementation((command: string) => {
      if (command === "render_state") return Promise.resolve(viewWith([[volumeUp]]));
      if (command === "take_plugin_stops") return Promise.resolve(untold.splice(0));
      return Promise.reject(new Error(`unexpected command ${command}`));
    });
    return untold;
  }
  const shown = async () => {
    await screen.findByRole("button", { name: "Volume up" });
    await act(async () => {});
  };

  test("before the page was there is told as it loads, and not once more as it loads again", async () => {
    stops([METER]);
    const { unmount } = render(<App />);
    await shown();
    expect(lines()).toEqual(LINES);
    await userEvent.click(screen.getByRole("alert"));
    await act(async () => emit("plugin-stopped", null));
    expect(lines()).toEqual([]);
    unmount();
    render(<App />);
    await shown();
    expect(lines()).toEqual([]);
  });

  test("with the page listening is told as it stops", async () => {
    const untold = stops([]);
    render(<App />);
    await shown();
    expect(lines()).toEqual([]);
    untold.push(METER);
    await act(async () => emit("plugin-stopped", null));
    expect(lines()).toEqual(LINES);
  });

  // The event went out to nobody, so what is asked before the page listens would be too soon.
  test("as the page starts to listen is told", async () => {
    const untold = stops([]);
    let listens: () => void = () => {};
    listenMock.mockImplementation((event) => {
      if (event !== "plugin-stopped") return Promise.resolve(unlisten);
      return new Promise((resolve) => (listens = () => resolve(unlisten)));
    });
    render(<App />);
    await shown();
    untold.push(METER);
    await act(async () => listens());
    expect(lines()).toEqual(LINES);
  });

  // With the panel off this computer Rust keeps it, and it is back with `panel-changed`.
  test("while the panel was not on this computer is told as it is back", async () => {
    const untold = stops([]);
    render(<App />);
    await shown();
    untold.push(METER);
    await act(async () => emit("panel-changed", null));
    await waitFor(() => expect(lines()).toEqual(LINES));
  });
});

// Six subscriptions: `panel-changed`, `panel-readings`, `template-error`, `template-question`, `plugin-stopped` and `language-changed`.
test("stops listening on unmount", async () => {
  backend(viewWith([[volumeUp]]));
  const { unmount } = render(<App />);
  await screen.findByRole("button", { name: "Volume up" });
  unmount();
  expect(unlisten).toHaveBeenCalledTimes(6);
});

test("stops listening when unmounted before listen resolves", async () => {
  backend(viewWith([[volumeUp]]));
  const resolvers: ((fn: () => void) => void)[] = [];
  listenMock.mockImplementation(
    () => new Promise((resolve) => resolvers.push(resolve as (fn: () => void) => void)),
  );
  const { unmount } = render(<App />);
  unmount();
  expect(unlisten).not.toHaveBeenCalled();
  expect(resolvers).toHaveLength(6);
  await act(async () => resolvers.forEach((resolve) => resolve(unlisten)));
  expect(unlisten).toHaveBeenCalledTimes(6);
});

/** What `list_templates` answers: Plinth's two, `Night Shift` on the panel, and one of the user. */
const templates: TemplateList = {
  active: named("builtin:desktop/", "Night Shift"),
  app: null,
  waiting: null,
  locked: false,
  panelOff: false,
  question: null,
  builtin: [
    named("builtin:desktop/", "Night Shift"),
    named("builtin:features.yaml", "Features"),
  ],
  user: [named("raid.yaml", "raid")],
  embedded: "Desktop",
};

/** The settings window opens on one display, and every change of the display or the template is refused with `refusal`. */
function settingsBackend(refusal: string | Reason = "unexpected") {
  invokeMock.mockImplementation((command: string) => {
    if (command === "render_state") return Promise.resolve(viewWith([[volumeUp]]));
    if (command === "template_images") return Promise.resolve({});
    if (command === "list_displays") {
      return Promise.resolve([
        { id: "\\\\.\\DISPLAY1", name: "DISPLAY1", x: 0, y: 0, width: 1920, height: 1080, scale: 1, primary: true },
      ]);
    }
    if (command === "display_settings") {
      return Promise.resolve({
        monitor: null,
        fullScreen: false,
        keySize: "medium",
        keyInUse: "small",
        keysThatFit: ["small", "medium", "large"],
        templateSetsKeys: false,
        layout: "fill",
        motion: "always",
        movingPictures: "quality",
        keepMouseOff: true,
        keepWindowsOff: true,
        sidebarSide: "right",
        fitRows: 4,
        fitCols: 10,
        panelWidth: 900,
        panelHeight: 300,
        placed: { monitor: "\\\\.\\DISPLAY1", fullScreen: false },
        onScreen: true,
      });
    }
    if (command === "list_templates") return Promise.resolve(templates);
    if (command === "list_applications") {
      return Promise.resolve({ supported: false, applications: [], error: null });
    }
    if (command === "set_display_settings" || command === "set_template") return Promise.reject(refusal);
    return Promise.reject(new Error(`unexpected command ${command}`));
  });
  window.location.hash = "#settings";
}

test("renders the settings view on #settings, with the panel only as a picture", async () => {
  settingsBackend();
  const { container } = render(<App />);
  expect(await screen.findByRole("group", { name: "Where the panel goes" })).toBeTruthy();
  await waitFor(() => expect(container.querySelector(".panel-miniature .panel")?.textContent).toContain("Volume up"));
  expect(container.querySelectorAll(".panel")).toHaveLength(1);
  // None of its keys is a button of the window: only the entries of the menu.
  // The templates have their section between the panel and the buttons now.
  expect(screen.queryAllByRole("button").map((button) => button.textContent)).toEqual(["Panel", "Templates", "Buttons", "Plugins"]);
  expect(screen.queryByRole("alert")).toBeNull();
  // It listens only to the language, to what asks before losing changes, and to what makes it read the settings, or the picture, again, and to whether it may be larger: its window may
  // listen, and nothing else (`capabilities/settings.json`).
  await waitFor(() => expect(listenMock).toHaveBeenCalledTimes(10));
  expect([...new Set(listenMock.mock.calls.map(([event]) => event))].sort()).toEqual([
    "language-changed",
    "panel-changed",
    "panel-readings",
    "settings-changed",
    "settings-close-asked",
    "settings-room",
  ]);
});

test("the settings window shows a refusal at its foot, until another choice", async () => {
  settingsBackend("`tall` does not fit this display");
  render(<App />);
  await userEvent.click(await screen.findByRole("radio", { name: "Full screen" }));

  const alert = await screen.findByRole("alert");
  expect(alert.textContent).toBe("tall does not fit this display");
  // Outside of what scrolls.
  expect(alert.closest(".settings-window__body")).toBeNull();
  expect(alert.closest("main.settings-window")).not.toBeNull();

  await userEvent.click(screen.getByRole("radio", { name: "Window" }));
  expect(screen.queryByRole("alert")).toBeNull();
});

/** Why `raid` did not load, as Rust says it to a Plinth in Spanish. */
const IN_SPANISH: Reason = {
  message: "`raid` no se cargó: falta `id` en `/pages/0`",
  original: 'the template does not satisfy the schema at `/pages/0`: "id" is a required property',
};
const WITH_ORIGINAL =
  'raid no se cargó: falta id en /pages/0 (the template does not satisfy the schema at /pages/0: "id" is a required property)';

test.each<[string, Reason, string]>([
  ["with its original after it, in brackets", IN_SPANISH, WITH_ORIGINAL],
  ["once, without one", { message: "`raid` did not load: missing `id`", original: null }, "raid did not load: missing id"],
])("a refusal is said at the foot of the settings %s", async (_, refusal, said) => {
  settingsBackend(refusal);
  render(<App />);
  const foot = async () => (await screen.findByRole("alert")).textContent;

  // By the template, and by the display.
  await userEvent.selectOptions(await screen.findByRole("combobox", { name: "Template" }), "raid");
  expect(await foot()).toBe(said);
  await userEvent.click(screen.getByRole("radio", { name: "Window" }));
  expect(screen.queryByRole("alert")).toBeNull();
  await userEvent.click(screen.getByRole("radio", { name: "Full screen" }));
  expect(await foot()).toBe(said);
});

test("a refusal at the foot stays whole as it came out in another language", async () => {
  window.history.replaceState(null, "", "/?lang=es");
  settingsBackend(IN_SPANISH);
  render(<App />);
  await userEvent.selectOptions(await screen.findByRole("combobox", { name: "Plantilla" }), "raid");
  expect((await screen.findByRole("alert")).textContent).toBe(WITH_ORIGINAL);

  await act(async () => emit("language-changed", "en"));

  expect(await screen.findByRole("combobox", { name: "Template" })).toBeTruthy();
  expect(screen.getByRole("alert").textContent).toBe(WITH_ORIGINAL);
});

test("the settings window says when the settings could not be read", async () => {
  settingsBackend();
  const answer = invokeMock.getMockImplementation()!;
  invokeMock.mockImplementation((command, args, options) =>
    command === "display_settings" ? Promise.reject("poisoned lock") : answer(command, args, options),
  );
  render(<App />);
  expect((await screen.findByRole("alert")).textContent).toBe("poisoned lock");
});

/** The settings window, with `answers` for some commands and the ones of `settingsBackend` for the rest. */
function settingsWith(answers: Record<string, () => Promise<unknown>>) {
  settingsBackend();
  const answer = invokeMock.getMockImplementation()!;
  invokeMock.mockImplementation((command, args, options) => answers[command]?.() ?? answer(command, args, options));
}

const templatePicker = () => screen.findByRole<HTMLSelectElement>("combobox", { name: "Template" });

/** What the picker shows: the text of its chosen option. */
const shownIn = (picker: HTMLSelectElement) => picker.selectedOptions[0]?.text;

test("the settings window has the templates over the settings", async () => {
  settingsBackend();
  const { container } = render(<App />);
  const picker = await templatePicker();
  expect(shownIn(picker)).toBe("Night Shift");
  const head = picker.closest("main.settings-window > header.settings-window__head");
  expect(head).not.toBeNull();
  const body = container.querySelector(".settings-window__body")!;
  expect(head!.compareDocumentPosition(body) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
});

test("the settings window shows a refused template at its foot, and another choice clears it", async () => {
  settingsBackend("`raid` did not load: page grid width");
  render(<App />);
  const picker = await templatePicker();
  await userEvent.selectOptions(picker, "raid");

  expect(invokeMock).toHaveBeenCalledWith("set_template", { key: "raid.yaml" });
  const alert = await screen.findByRole("alert");
  expect(alert.textContent).toBe("raid did not load: page grid width");
  expect(alert.closest(".settings-window__head, .settings-window__body")).toBeNull();
  await waitFor(() => expect(shownIn(picker)).toBe("Night Shift"));

  // Any choice of the window clears it.
  await userEvent.click(screen.getByRole("radio", { name: "Window" }));
  expect(screen.queryByRole("alert")).toBeNull();
});

test("the applications say why a template is not on the panel, with its original after it", async () => {
  const application = (name: string, problem: Reason | null): Application => ({
    program: `${name}.exe`,
    name,
    template: named("raid.yaml", "raid"),
    problem,
  });
  const applications = [
    application("One", { message: "falta `id`", original: "missing `id`" }),
    application("Two", { message: "missing `id`", original: null }),
    application("Three", null),
  ];
  settingsWith({ list_applications: () => Promise.resolve({ supported: true, applications, error: null }) });
  render(<App />);
  await userEvent.click(await screen.findByRole("button", { name: "Applications" }));

  /** What is said of the template of `name`: the description of its `select`. */
  const saidOf = async (name: string) => {
    const select = await screen.findByRole("combobox", { name: `Template for ${name}` });
    const by = select.getAttribute("aria-describedby");
    return by && document.getElementById(by)?.textContent;
  };
  expect(await saidOf("One")).toBe("falta id (missing id)");
  expect(await saidOf("Two")).toBe("missing id");
  expect(await saidOf("Three")).toBeNull();
});

test("a panel taken off that could not be saved says why, and its box says what holds", async () => {
  const why = "prefs.json could not be written: disk full";
  let onScreen = true;
  settingsBackend();
  const answer = invokeMock.getMockImplementation()!;
  invokeMock.mockImplementation(async (command, args, options) => {
    if (command === "display_settings") return { ...((await answer(command, args, options)) as object), onScreen };
    if (command !== "set_panel_on_screen") return answer(command, args, options);
    // As Rust does: it is taken off all the same, which it tells before it answers.
    onScreen = (args as { on: boolean }).on;
    emit("settings-changed");
    throw why;
  });
  render(<App />);
  const box = await screen.findByRole("checkbox", { name: "Show the panel on this PC" });
  expect(box).toHaveProperty("checked", true);

  await userEvent.click(box);

  expect((await screen.findByRole("alert")).textContent).toBe(why);
  await waitFor(() => expect(box).toHaveProperty("checked", false));
  expect(screen.getByRole("alert").textContent).toBe(why);
});

test("a change of the applications that is refused is said with its original after it", async () => {
  const refuse = () => Promise.reject(IN_SPANISH);
  const applications: Application[] = [
    { program: "one.exe", name: "One", template: named("raid.yaml", "raid"), problem: null },
  ];
  settingsWith({
    list_applications: () => Promise.resolve({ supported: true, applications, error: null }),
    set_application: refuse,
    remove_application: refuse,
    open_applications: refuse,
      });
  render(<App />);
  await userEvent.click(await screen.findByRole("button", { name: "Applications" }));
  const view = within(await screen.findByRole("region", { name: "Applications" }));
  const foot = async () => (await screen.findByRole("alert")).textContent;

  await userEvent.selectOptions(await view.findByRole("combobox"), "Features");
  expect(await foot()).toBe(WITH_ORIGINAL);
  // Another section takes the reason away, so each one is a new one.
  for (const button of ["Remove One", "Add application…"]) {
    await userEvent.click(screen.getByRole("button", { name: "Panel" }));
    expect(screen.queryByRole("alert")).toBeNull();
    await userEvent.click(screen.getByRole("button", { name: "Applications" }));
    await userEvent.click(await screen.findByRole("button", { name: button }));
    expect(await foot(), button).toBe(WITH_ORIGINAL);
  }
});

test("the template picked is shown while it is answered, and the one there was if it is refused", async () => {
  settingsBackend();
  const answer = invokeMock.getMockImplementation()!;
  let refuse: (reason: string) => void = () => {};
  invokeMock.mockImplementation((command, args, options) =>
    command === "set_template" ? new Promise((_, reject) => (refuse = reject)) : answer(command, args, options),
  );
  render(<App />);
  const picker = await templatePicker();
  await userEvent.selectOptions(picker, "raid");
  expect(shownIn(picker)).toBe("raid");
  expect(picker.getAttribute("aria-busy")).toBe("true");

  await act(async () => refuse("`raid` did not load"));
  expect(shownIn(picker)).toBe("Night Shift");
  expect(picker.getAttribute("aria-busy")).toBe("false");
});

test("the template picked stays shown when another read overtakes the one it asked for", async () => {
  settingsBackend();
  const answer = invokeMock.getMockImplementation()!;
  const lists: ((list: unknown) => void)[] = [];
  let hold = false;
  invokeMock.mockImplementation((command, args, options) => {
    if (command === "set_template") return Promise.resolve();
    if (command === "list_templates" && hold) return new Promise((resolve) => lists.push(resolve));
    return answer(command, args, options);
  });
  render(<App />);
  const picker = await templatePicker();
  hold = true;
  await userEvent.selectOptions(picker, "raid");
  await waitFor(() => expect(lists).toHaveLength(1));
  await act(async () => void window.dispatchEvent(new Event("focus")));
  expect(lists).toHaveLength(2);

  await act(async () => lists[0](templates));
  expect(shownIn(picker)).toBe("raid");
  await act(async () => lists[1]({ ...templates, active: named("raid.yaml", "raid") }));
  expect(shownIn(picker)).toBe("raid");
  expect(picker.getAttribute("aria-busy")).toBe("false");
});

test("another template clears why the last one was refused", async () => {
  settingsBackend();
  const answer = invokeMock.getMockImplementation()!;
  let refuse = true;
  invokeMock.mockImplementation((command, args, options) => {
    if (command !== "set_template") return answer(command, args, options);
    return refuse ? Promise.reject("`raid` did not load") : Promise.resolve();
  });
  render(<App />);
  const picker = await templatePicker();
  await userEvent.selectOptions(picker, "raid");
  await screen.findByRole("alert");

  refuse = false;
  await waitFor(() => expect(picker.getAttribute("aria-busy")).toBe("false"));
  await userEvent.selectOptions(picker, "raid");
  await waitFor(() => expect(screen.queryByRole("alert")).toBeNull());
});

test("the settings window says when the templates could not be listed, and keeps its settings", async () => {
  settingsWith({ list_templates: () => Promise.reject("poisoned lock") });
  render(<App />);
  expect((await screen.findByRole("alert")).textContent).toBe("poisoned lock");
  expect(await screen.findByRole("group", { name: "Where the panel goes" })).toBeTruthy();
  // With no list there is nothing to choose from. The animations and the moving pictures are lists too, and theirs are there.
  expect(screen.getAllByRole("combobox").map((list) => (list as HTMLSelectElement).labels[0].textContent)).toEqual([
    "Animations",
    "Moving pictures",
  ]);
});

test("a template that waits is not said to wait for a display when the displays are not known", async () => {
  settingsWith({
    list_templates: () => Promise.resolve({ ...templates, waiting: named("raid.yaml", "raid") }),
    list_displays: () => Promise.reject("no displays"),
  });
  const { container } = render(<App />);
  expect(shownIn(await templatePicker())).toBe("Night Shift");
  await waitFor(() =>
    expect(container.querySelector(".settings-window__waiting")?.textContent).toBe(
      "raid is not on the panel: it does not load or fit.",
    ),
  );
});

test("the settings window stops listening, to its focus too, on unmount", async () => {
  settingsBackend();
  const { unmount } = render(<App />);
  await templatePicker();
  await waitFor(() => expect(listenMock).toHaveBeenCalledTimes(10));
  const lists = () => invokeMock.mock.calls.filter(([command]) => command === "list_templates").length;
  const before = lists();
  await act(async () => void window.dispatchEvent(new Event("focus")));
  expect(lists()).toBe(before + 1);

  unmount();
  expect(unlisten).toHaveBeenCalledTimes(listenMock.mock.calls.length);
  await act(async () => void window.dispatchEvent(new Event("focus")));
  expect(lists()).toBe(before + 1);
});
