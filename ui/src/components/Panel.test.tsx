import { invoke } from "@tauri-apps/api/core";
import { act, fireEvent, render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, expect, test, vi } from "vitest";

import type { RenderView, TemplateQuestion } from "../adapters/panelApi";
import { usePanelStore } from "../store/panelStore";
import sliceTheme from "../testing/fixtures/slice-theme.json";
import { appComponent, component, viewWith } from "../testing/views";
import { TextsProvider } from "../texts";
import { Panel } from "./Panel";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));

const invokeMock = vi.mocked(invoke);

const sidebar = [
  appComponent("lock", "Lock", "toggle_lock"),
  appComponent("switch_side", "Switch side", "switch_sidebar"),
];

function showing(view: RenderView) {
  usePanelStore.setState({ view });
  invokeMock.mockResolvedValue(view);
  return render(<Panel />);
}

beforeEach(() => {
  invokeMock.mockReset();
  usePanelStore.setState(usePanelStore.getInitialState(), true);
});

test("the sidebar goes before the page on the left", () => {
  showing(viewWith([[component("volume_up")]], { sidebar, sidebarSide: "left" }));
  const aside = screen.getByRole("complementary", { name: "Sidebar" });
  const page = screen.getByRole("region", { name: "Page" });
  expect(aside.compareDocumentPosition(page) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
});

test("the sidebar goes after the page on the right", () => {
  showing(viewWith([[component("volume_up")]], { sidebar, sidebarSide: "right" }));
  const aside = screen.getByRole("complementary", { name: "Sidebar" });
  const page = screen.getByRole("region", { name: "Page" });
  expect(page.compareDocumentPosition(aside) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
});

test("the lock button keeps its label, shows pressed, and the panel is marked while locked", () => {
  const { container } = showing(viewWith([[component("volume_up")]], { sidebar, locked: true }));
  const lock = screen.getByRole("button", { name: "Lock" });
  expect(lock.getAttribute("aria-pressed")).toBe("true");
  expect(container.querySelector('[data-locked="true"]')).not.toBeNull();
});

test("the lock button is not pressed while unlocked", () => {
  showing(viewWith([[component("volume_up")]], { sidebar, locked: false }));
  expect(screen.getByRole("button", { name: "Lock" }).getAttribute("aria-pressed")).toBe("false");
});

test("in Spanish a screen reader hears the parts of the panel in it, and the template's buttons as they are", () => {
  usePanelStore.setState({ view: viewWith([[component("volume_up", "Volume up")], []], { sidebar, locked: true }) });
  render(
    <TextsProvider language="es">
      <Panel />
    </TextsProvider>,
  );
  const aside = screen.getByRole("complementary", { name: "Barra lateral" });
  expect(within(aside).getByRole("img", { name: "Página 1 de 2" })).toBeTruthy();
  expect(within(aside).getAllByRole("button").map((button) => button.textContent)).toEqual(["Lock", "Switch side"]);
  expect(within(screen.getByRole("region", { name: "Página" })).getByRole("button", { name: "Volume up" })).toBeTruthy();
});

/** Every text of a button on the panel, with the language it is in as its page says and how it is read. */
function textsOf(container: HTMLElement) {
  const panel = container.querySelector<HTMLElement>(".panel")!;
  return [...panel.querySelectorAll<HTMLElement>(".plinth-button__label, .plinth-button__sublabel")].map((text) => {
    const said = text.closest("[lang]");
    return [
      text.textContent,
      said !== null && panel.contains(said) ? said.getAttribute("lang") : null,
      text.getAttribute("dir"),
    ];
  });
}

const jump = { ...component("jump", "קפיצה 2"), sublabel: "Space" };

test("the texts of the template say their language, on the page and in the sidebar", () => {
  const { container } = showing(viewWith([[jump]], { sidebar, language: "he" }));
  expect(textsOf(container)).toEqual([
    ["קפיצה 2", "he", "auto"],
    ["Space", "he", "auto"],
    ["Lock", "he", "auto"],
    ["Switch side", "he", "auto"],
  ]);
  // The language of the template is not the one of Plinth, nor of its window.
  expect(document.documentElement.getAttribute("lang")).not.toBe("he");
});

test("a template that does not say its language has none on its texts", () => {
  const { container } = showing(viewWith([[jump]], { sidebar, language: null }));
  expect(textsOf(container)).toEqual([
    ["קפיצה 2", null, "auto"],
    ["Space", null, "auto"],
    ["Lock", null, "auto"],
    ["Switch side", null, "auto"],
  ]);
  expect(container.querySelector(".panel [lang], .panel[lang]")).toBeNull();
});

test("Switch side presses its component", async () => {
  showing(viewWith([[component("volume_up")]], { sidebar }));
  await userEvent.click(screen.getByRole("button", { name: "Switch side" }));
  expect(invokeMock).toHaveBeenCalledWith("press", { componentId: "switch_side", viewKey: "root/p0" });
});

test("the mouse buttons show pressed while the mouse is kept off, in the sidebar and on the page", () => {
  const withMouse = [...sidebar, appComponent("mouse", "Mouse", "toggle_mouse_guard", 2)];
  const onPage = appComponent("page_mouse", "Page mouse", "toggle_mouse_guard");
  const { unmount } = showing(viewWith([[onPage]], { sidebar: withMouse, mouseGuard: true }));
  expect(screen.getByRole("button", { name: "Mouse" }).getAttribute("aria-pressed")).toBe("true");
  expect(screen.getByRole("button", { name: "Page mouse" }).getAttribute("aria-pressed")).toBe("true");
  // Only a toggle says whether it is pressed.
  expect(screen.getByRole("button", { name: "Switch side" }).hasAttribute("aria-pressed")).toBe(false);
  unmount();

  showing(viewWith([[onPage]], { sidebar: withMouse, mouseGuard: false }));
  expect(screen.getByRole("button", { name: "Mouse" }).getAttribute("aria-pressed")).toBe("false");
  expect(screen.getByRole("button", { name: "Page mouse" }).getAttribute("aria-pressed")).toBe("false");
});

test("the panel background stands still with motion reduced", () => {
  const gif = "data:image/gif;base64,R0lGODlh";
  const still = "data:image/png;base64,iVBORw0KGgo=";
  usePanelStore.setState({ images: { t1i0: gif, "t1i0-still": still } });
  const { container } = showing(
    viewWith([[component("volume_up")]], { sidebar, motion: "reduced", panelBackgroundId: "t1i0" }),
  );
  const panel = container.querySelector<HTMLElement>(".panel");
  expect(panel?.style.backgroundImage).toBe(`url("${still}")`);
  expect(panel?.hasAttribute("data-panel-background")).toBe(true);
});

test("the panel has no background without an image that passes", () => {
  const panelOf = (images: Record<string, string>) => {
    usePanelStore.setState({ images });
    const { container, unmount } = showing(
      viewWith([[component("volume_up")]], { sidebar, panelBackgroundId: "t1i0" }),
    );
    const panel = container.querySelector<HTMLElement>(".panel");
    const drawn = { image: panel?.style.backgroundImage, marked: panel?.hasAttribute("data-panel-background") };
    unmount();
    return drawn;
  };
  // Its image not come yet, and one `safeImageSrc` refuses.
  expect(panelOf({})).toEqual({ image: "", marked: false });
  expect(panelOf({ t1i0: "http://127.0.0.1:9/x.png" })).toEqual({ image: "", marked: false });
});

test("the template theme is set on the panel", () => {
  const { container } = showing(viewWith([[component("volume_up")]], { sidebar, theme: sliceTheme }));
  const panel = container.querySelector<HTMLElement>(".panel");
  expect(panel?.style.getPropertyValue("--plinth-color-button-background-rest")).toBe("#1e1e2e");
});

test("the panel says its theme", () => {
  const { container, unmount } = showing(viewWith([[component("volume_up")]], { sidebar }));
  expect(container.querySelector(".panel")?.getAttribute("data-plinth-theme")).toBe("default");
  unmount();

  // The name Rust sends, whichever it is.
  const named = showing(viewWith([[component("volume_up")]], { sidebar, themeName: "neon" }));
  expect(named.container.querySelector(".panel")?.getAttribute("data-plinth-theme")).toBe("neon");
});

test("a lifted finger asks Rust to restore the cursor", () => {
  vi.useFakeTimers();
  try {
    const { container } = showing(viewWith([[component("volume_up")]], { sidebar }));
    const panel = container.querySelector<HTMLElement>(".panel")!;
    const restores = () => invokeMock.mock.calls.filter(([cmd]) => cmd === "touch_ended").length;

    fireEvent.pointerDown(panel, { pointerType: "mouse", pointerId: 1 });
    fireEvent.pointerUp(panel, { pointerType: "mouse", pointerId: 1 });
    vi.advanceTimersByTime(100);
    expect(restores()).toBe(0);

    fireEvent.pointerDown(panel, { pointerType: "touch", pointerId: 2 });
    fireEvent.pointerUp(panel, { pointerType: "touch", pointerId: 2 });
    vi.advanceTimersByTime(100);
    expect(restores()).toBe(1);
  } finally {
    vi.useRealTimers();
  }
});

const quit = appComponent("quit", "Quit", "quit", 2);

/** The presses sent to Rust so far. */
const presses = () => invokeMock.mock.calls.filter(([cmd]) => cmd === "press");

/** The dialog on screen, by its name. */
const dialog = () => screen.getByRole("alertdialog", { name: "Quit Plinth?" });

/** Quit in the sidebar, outside the dialog. */
const sidebarQuit = () =>
  within(screen.getByRole("complementary", { name: "Sidebar" })).getByRole("button", { name: "Quit" });

test.each([
  ["in the sidebar", viewWith([[component("volume_up")]], { sidebar: [...sidebar, quit] }), "Sidebar", "complementary"],
  ["on a page", viewWith([[appComponent("quit", "Quit", "quit")]], { sidebar }), "Page", "region"],
] as const)("quit asks before it presses, %s", async (_, view, name, role) => {
  showing(view);

  await userEvent.click(within(screen.getByRole(role, { name })).getByRole("button", { name: "Quit" }));

  expect(dialog()).toBeTruthy();
  expect(presses()).toEqual([]);
});

/** How long the question takes no answer: the time of a double tap. */
const DEAF_MS = 300;
let now = 1_000;
/** From here on the time is `now`, and only the test moves it: on a slow machine a tap comes too late to be a second one. */
const stopTheClock = () => vi.spyOn(performance, "now").mockImplementation(() => now);
afterEach(() => vi.restoreAllMocks());
/** Until the question takes an answer. */
const untilItListens = () => (now += DEAF_MS);

test("the question takes no answer while the tap that asked it may be a double one", async () => {
  showing(viewWith([[component("volume_up")]], { sidebar: [...sidebar, quit] }));
  stopTheClock();
  await userEvent.click(sidebarQuit());
  now += DEAF_MS - 1;
  for (const name of ["Quit", "Cancel"]) await userEvent.click(within(dialog()).getByRole("button", { name }));
  const layer = dialog().parentElement!;
  fireEvent.pointerDown(layer, { pointerId: 1, button: 0, pointerType: "mouse" });
  fireEvent.pointerUp(layer, { pointerId: 1, button: 0, pointerType: "mouse" });
  expect(dialog()).toBeTruthy();
  expect(presses()).toEqual([]);
  now += 1;
  await act(() => new Promise<void>((done) => setTimeout(done, 0)));
  expect(presses(), "nor is it kept for later").toEqual([]);
  await userEvent.click(within(dialog()).getByRole("button", { name: "Cancel" }));
  expect(screen.queryByRole("alertdialog")).toBeNull();

  // Asked again, it is another question.
  await userEvent.click(sidebarQuit());
  now += DEAF_MS - 1;
  await userEvent.click(within(dialog()).getByRole("button", { name: "Quit" }));
  expect(presses()).toEqual([]);
  now += 1;
  await userEvent.click(within(dialog()).getByRole("button", { name: "Quit" }));
  expect(presses()).toHaveLength(1);
});

test("confirming in the dialog sends the press", async () => {
  showing(viewWith([[component("volume_up")]], { sidebar: [...sidebar, quit] }));
  stopTheClock();
  await userEvent.click(sidebarQuit());
  untilItListens();

  await userEvent.click(within(dialog()).getByRole("button", { name: "Quit" }));

  expect(presses()).toEqual([["press", { componentId: "quit", viewKey: "root/p0", confirmed: true }]]);
  expect(screen.queryByRole("alertdialog")).toBeNull();
});

test("Cancel and a tap outside close it", async () => {
  showing(viewWith([[component("volume_up")]], { sidebar: [...sidebar, quit] }));
  stopTheClock();
  await userEvent.click(sidebarQuit());
  untilItListens();

  await userEvent.click(within(dialog()).getByRole("button", { name: "Cancel" }));
  expect(screen.queryByRole("alertdialog")).toBeNull();

  await userEvent.click(sidebarQuit());
  untilItListens();
  // A pointer that goes down and up on the dimmed layer itself, around the box.
  const layer = dialog().parentElement!;
  fireEvent.pointerDown(layer, { pointerId: 1, button: 0, pointerType: "mouse" });
  fireEvent.pointerUp(layer, { pointerId: 1, button: 0, pointerType: "mouse" });
  expect(screen.queryByRole("alertdialog")).toBeNull();

  expect(presses()).toEqual([]);
});

test("a pointer that goes down in the box and lifts on the layer keeps it open", async () => {
  showing(viewWith([[component("volume_up")]], { sidebar: [...sidebar, quit] }));
  await userEvent.click(sidebarQuit());
  // A mouse pressed on the box's text and dragged off it: only a pointer
  // that went down on the layer itself cancels.
  const layer = dialog().parentElement!;
  fireEvent.pointerDown(within(dialog()).getByText("Quit Plinth?"), { pointerId: 1, button: 0, pointerType: "mouse" });
  fireEvent.pointerUp(layer, { pointerId: 1, button: 0, pointerType: "mouse" });
  expect(dialog()).toBeTruthy();
  expect(presses()).toEqual([]);
});

test("another template or page closes it", async () => {
  const view = viewWith([[component("volume_up")], [component("browser")]], { sidebar: [...sidebar, quit] });
  showing(view);
  await userEvent.click(sidebarQuit());
  expect(dialog()).toBeTruthy();

  // Another template: a new generation, even with the same key.
  act(() => usePanelStore.setState({ view: { ...view, generation: 2 } }));
  expect(screen.queryByRole("alertdialog")).toBeNull();

  await userEvent.click(sidebarQuit());
  expect(dialog()).toBeTruthy();

  // Another page of the same template.
  act(() =>
    usePanelStore.setState({
      view: { ...viewWith([[component("volume_up")], [component("browser")]], { sidebar: [...sidebar, quit], at: 1 }), generation: 2 },
    }),
  );
  expect(screen.queryByRole("alertdialog")).toBeNull();

  expect(presses()).toEqual([]);
});

test("a refreshed view keeps it open", async () => {
  const view = viewWith([[component("volume_up")]], { sidebar: [...sidebar, quit] });
  showing(view);
  await userEvent.click(sidebarQuit());

  // The same template and page, answered again, as after a change of settings.
  act(() => usePanelStore.setState({ view: { ...view, motion: "reduced" } }));

  expect(dialog()).toBeTruthy();
  expect(presses()).toEqual([]);
});

// It went to Rust, which refused it. With the lock gone by then, Rust would have closed Plinth.
test.each([
  ["in the sidebar", { page: [component("volume_up")], sidebar: [...sidebar, { ...quit, enabled: false }] }, "Sidebar", "complementary"],
  ["on a page", { page: [{ ...quit, enabled: false }], sidebar }, "Page", "region"],
] as const)("a quit the lock stops sends nothing, %s", async (_, shown, name, role) => {
  showing(viewWith([[...shown.page]], { sidebar: [...shown.sidebar], locked: true }));
  const button = within(screen.getByRole(role, { name })).getByRole("button", { name: "Quit" });

  await userEvent.click(button);
  for (const pointerType of ["touch", "pen"]) {
    fireEvent.pointerDown(button, { pointerId: 2, button: 0, pointerType });
    fireEvent.pointerUp(button, { pointerId: 2, button: 0, pointerType });
  }
  // As Enter and Space press it.
  fireEvent.click(button, { detail: 0 });

  expect(presses()).toEqual([]);
  expect(screen.queryByRole("alertdialog")).toBeNull();
});

test("just unlocked, Quit closes nothing until the panel is drawn again", async () => {
  const drawn = (locked: boolean) =>
    viewWith([[component("volume_up")]], { sidebar: [appComponent("lock", "Lock", "toggle_lock"), { ...quit, enabled: !locked }], locked });
  showing(drawn(true));
  // Rust has let the lock go, and its answer is still on its way; and so is the view that Quit asks for.
  const waiting: ((view: RenderView) => void)[] = [];
  let isAnswered = false;
  invokeMock.mockImplementation((cmd) => {
    if (cmd !== "press" && cmd !== "render_state") return Promise.resolve(null);
    return isAnswered ? Promise.resolve(drawn(false)) : new Promise((resolve) => waiting.push(resolve));
  });
  await userEvent.click(screen.getByRole("button", { name: "Lock" }));
  const unlocking = ["press", { componentId: "lock", viewKey: "root/p0" }];
  expect(presses()).toEqual([unlocking]);

  await userEvent.click(sidebarQuit());
  await userEvent.dblClick(sidebarQuit());
  expect(presses()).toEqual([unlocking]);
  expect(screen.queryByRole("alertdialog")).toBeNull();

  await act(async () => {
    isAnswered = true;
    for (const answer of waiting) answer(drawn(false));
  });
  expect(presses(), "what was pressed before is not remembered").toEqual([unlocking]);
  expect(screen.queryByRole("alertdialog")).toBeNull();
  await userEvent.click(sidebarQuit());
  expect(dialog()).toBeTruthy();
  expect(presses()).toEqual([unlocking]);
});

const raidAsked: TemplateQuestion = { id: 3, app: "Enshrouded", uses: "niebla/", onPanel: "niebla/", asked: "tools" };

/** The question on screen, by its name. */
const question = () => screen.getByRole("alertdialog", { name: "Change to `tools`?" });

/** The answers sent to Rust so far. */
const answers = () => invokeMock.mock.calls.filter(([cmd]) => cmd === "answer_template_question");

/** The panel of `view` with the question on it. */
function asking(view: RenderView) {
  const shown = showing(view);
  act(() => usePanelStore.getState().showQuestion(raidAsked));
  return shown;
}

test.each([
  ["Keep `niebla/`", false],
  ["Change", true],
] as const)("%s closes the question and sends its answer", async (name, change) => {
  asking(viewWith([[component("volume_up")]], { sidebar }));

  await userEvent.click(within(question()).getByRole("button", { name }));

  expect(answers()).toEqual([["answer_template_question", { id: 3, change }]]);
  expect(screen.queryByRole("alertdialog")).toBeNull();
  expect(presses()).toEqual([]);
});

test("a tap outside the question keeps the template", () => {
  asking(viewWith([[component("volume_up")]], { sidebar }));
  const layer = question().parentElement!;

  // A lift alone, of a pointer that was down before the question came, answers nothing.
  fireEvent.pointerUp(layer, { pointerId: 1, button: 0, pointerType: "mouse" });
  expect(question()).toBeTruthy();
  expect(answers()).toEqual([]);

  fireEvent.pointerDown(layer, { pointerId: 1, button: 0, pointerType: "mouse" });
  fireEvent.pointerUp(layer, { pointerId: 1, button: 0, pointerType: "mouse" });
  expect(answers()).toEqual([["answer_template_question", { id: 3, change: false }]]);
  expect(screen.queryByRole("alertdialog")).toBeNull();
  expect(presses()).toEqual([]);
});

test("the question stays though another page or view comes on screen: Rust takes it away", () => {
  const pages = [[component("volume_up")], [component("browser")]];
  const view = viewWith(pages, { sidebar });
  asking(view);

  act(() => usePanelStore.setState({ view: { ...view, motion: "reduced" } }));
  expect(question()).toBeTruthy();
  act(() => usePanelStore.setState({ view: viewWith(pages, { sidebar, at: 1 }) }));
  expect(question()).toBeTruthy();
  expect(answers()).toEqual([]);

  act(() => usePanelStore.getState().showQuestion(null));
  expect(screen.queryByRole("alertdialog")).toBeNull();
  expect(answers()).toEqual([]);
});
