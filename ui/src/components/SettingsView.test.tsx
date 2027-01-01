import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { act, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, expect, test, vi } from "vitest";

import type { Display, DisplaySettings, KeySize, LanguageCheck, Reason, WidgetCheck } from "../adapters/panelApi";
import { usePanelStore } from "../store/panelStore";
import { component, viewWith } from "../testing/views";
import { CATALOGUES, TextsProvider } from "../texts";
import type { UiLanguage } from "../texts/languages";
import { ContrastProblems, SettingsView } from "./SettingsView";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn() }));

const invokeMock = vi.mocked(invoke);
const listenMock = vi.mocked(listen);

/** The `unlisten` every subscription resolves to. */
let unlisten = vi.fn();
/** The handlers of each event the view listens to, by event name. */
let handlers: Record<string, ((event: { event: string; id: number; payload: unknown }) => void)[]> = {};

/** Fires `event` at every handler it has, as Rust does. */
function emit(event: string) {
  for (const handler of handlers[event] ?? []) handler({ event, id: 1, payload: null });
}

/** The settings the backend holds now: the commands change them, and a test can too. */
let saved: DisplaySettings;

const DISPLAY1 = "\\\\.\\DISPLAY1";
const DISPLAY2 = "\\\\.\\DISPLAY2";
const DISPLAY3 = "\\\\.\\DISPLAY3";

/** The main display, not the first of the list, and one at each side of it. */
const threeDisplays: Display[] = [
  { id: DISPLAY2, name: "DISPLAY2", x: 2560, y: 0, width: 1920, height: 480, scale: 1, primary: false },
  { id: DISPLAY1, name: "DISPLAY1", x: 0, y: 0, width: 2560, height: 1440, scale: 1, primary: true },
  { id: DISPLAY3, name: "DISPLAY3", x: -1920, y: 0, width: 1920, height: 1080, scale: 1, primary: false },
];

/** The displays connected now; a test can change them. */
let displays: Display[];

/** Where the panel is for the choice in `saved`: on that display, or the window on the main one, as Rust places it. */
function placedNow(): DisplaySettings["placed"] {
  if (saved.monitor !== null && displays.some(({ id }) => id === saved.monitor)) {
    return { monitor: saved.monitor, fullScreen: saved.fullScreen };
  }
  return { monitor: (displays.find(({ primary }) => primary) ?? displays[0])?.id ?? null, fullScreen: false };
}

/** The size of the panel at `placed`: its display's in full screen, and otherwise the window's, as Rust sizes it. */
function sizeAt({ monitor, fullScreen }: DisplaySettings["placed"]) {
  const on = fullScreen ? displays.find(({ id }) => id === monitor) : undefined;
  return { panelWidth: on?.width ?? 900, panelHeight: on?.height ?? 300 };
}

const SIZES: KeySize[] = ["small", "medium", "large"];

/** The size the panel uses with `Fixed keys` when `chosen` is saved: the largest of `fit` up to it, as Rust picks it. */
function inUse(chosen: KeySize, fit: KeySize[]): KeySize {
  return fit.filter((size) => SIZES.indexOf(size) <= SIZES.indexOf(chosen)).at(-1) ?? "small";
}

/**
 * The backend answers the settings with `fitRows` by `fitCols` and the
 * displays given, none unless told; the panel is where the saved choice puts
 * it, unless `patch` says `placed`. `set_display_settings`, `set_key_size`,
 * `set_keep_mouse_off`, `set_keep_windows_off`, `set_panel_on_screen` and `set_sidebar_side` save what they get and answer with all the settings.
 * The panel has one key, `Volume up`, and no images.
 */
function backend(fitRows: number, fitCols: number, patch: Partial<DisplaySettings> = {}, connected: Display[] = []) {
  displays = connected;
  saved = {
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
    fitRows,
    fitCols,
    panelWidth: 900,
    panelHeight: 300,
    placed: { monitor: null, fullScreen: false },
    onScreen: true,
    ...patch,
  };
  if (patch.placed === undefined) saved = { ...saved, placed: placedNow() };
  saved = { ...saved, ...sizeAt(saved.placed) };
  invokeMock.mockImplementation((command: string, args?: unknown) => {
    if (command === "list_displays") return Promise.resolve(displays);
    if (command === "display_settings") return Promise.resolve(saved);
    if (command === "render_state") return Promise.resolve(viewWith([[component("volume_up", "Volume up")]]));
    if (command === "template_images") return Promise.resolve({});
    if (command === "set_display_settings") {
      saved = { ...saved, ...(args as Pick<DisplaySettings, "monitor" | "fullScreen">) };
      saved = { ...saved, placed: placedNow() };
      saved = { ...saved, ...sizeAt(saved.placed) };
      return Promise.resolve(saved);
    }
    if (command === "set_key_size") {
      const { keySize } = args as Pick<DisplaySettings, "keySize">;
      saved = { ...saved, keySize, keyInUse: inUse(keySize, saved.keysThatFit) };
      return Promise.resolve(saved);
    }
    if (command === "set_moving_pictures") {
      saved = { ...saved, ...(args as Pick<DisplaySettings, "movingPictures">) };
      return Promise.resolve(saved);
    }
    if (command === "set_keep_mouse_off") {
      saved = { ...saved, keepMouseOff: (args as { on: boolean }).on };
      return Promise.resolve(saved);
    }
    if (command === "set_keep_windows_off") {
      saved = { ...saved, keepWindowsOff: (args as { on: boolean }).on };
      return Promise.resolve(saved);
    }
    if (command === "set_panel_on_screen") {
      saved = { ...saved, onScreen: (args as { on: boolean }).on };
      return Promise.resolve(saved);
    }
    if (command === "set_sidebar_side") {
      saved = { ...saved, sidebarSide: (args as { side: DisplaySettings["sidebarSide"] }).side };
      return Promise.resolve(saved);
    }
    return Promise.reject(new Error(`unexpected command ${command}`));
  });
}

/** The view, with what it says when a change is refused, or picked. */
function show() {
  const onError = vi.fn<(reason: Reason | null) => void>();
  return { onError, ...render(<SettingsView onError={onError} />) };
}

/** The three displays of `threeDisplays`, by the name the map gives them. */
const MAIN = "DISPLAY1, 2560 × 1440, main display";
const TOUCH = "DISPLAY2, 1920 × 480";
const SIDE = "DISPLAY3, 1920 × 1080";

const radio = (name: string) => screen.getByRole<HTMLInputElement>("radio", { name });

/** The names of the checked choices of the group `name`, by their label. */
async function checkedIn(name: string): Promise<string[]> {
  const group = await screen.findByRole("group", { name });
  return within(group)
    .getAllByRole<HTMLInputElement>("radio")
    .filter((input) => input.checked)
    .map((input) => [MAIN, TOUCH, SIDE, "Full screen", "Window"].find((label) => radio(label) === input) ?? "another");
}

/** What the view sent last to place the panel; undefined when it sent nothing. */
function lastPlace(): unknown {
  return invokeMock.mock.calls.filter(([command]) => command === "set_display_settings").at(-1)?.[1];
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
    (handlers[event] ??= []).push(handler as (typeof handlers)[string][number]);
    return Promise.resolve(unlisten);
  });
  usePanelStore.setState(usePanelStore.getInitialState(), true);
});

test("the key size says the grid that fits the panel", async () => {
  backend(3, 8);
  show();
  const hint = await screen.findByText("Your panel fits up to 3 rows × 8 keys");
  expect(hint.id).toBe("fit-hint");
  expect(screen.getByRole("group", { name: "Key size" }).getAttribute("aria-describedby")).toBe(
    "key-size-hint fit-hint",
  );
});

/** The three choices of `Key size`: name, whether it is checked and whether it can be picked. */
async function keySizes(): Promise<[string, boolean, boolean][]> {
  const group = await screen.findByRole("group", { name: "Key size" });
  return ["Small", "Medium", "Large"].map((name) => {
    const input = within(group).getByRole<HTMLInputElement>("radio", { name });
    return [name, input.checked, !input.disabled];
  });
}

test("with Fill screen the key size is the chosen one, greyed out, and says why", async () => {
  backend(4, 10, { keySize: "large", keyInUse: "small", layout: "fill" });
  show();
  expect(await keySizes()).toEqual([
    ["Small", false, false],
    ["Medium", false, false],
    ["Large", true, false],
  ]);
  expect(screen.getByText("Only for Fixed keys: Fill screen sizes keys itself").id).toBe("key-size-hint");
  expect(screen.queryByText("The size of every key")).toBeNull();
  expect(screen.getByText("Your panel fits up to 4 rows × 10 keys")).toBeTruthy();

  await userEvent.click(radio("Small"));
  await userEvent.click(radio("Large"));
  expect(invokeMock).not.toHaveBeenCalledWith("set_key_size", expect.anything());
});

test.each<[string, Partial<DisplaySettings>]>([
  ["not every size fits", { keySize: "large", keysThatFit: ["small"] }],
  ["the template sets its keys", { keySize: "large", templateSetsKeys: true }],
])("with Fill screen the line of the key size is the same when %s", async (_, patch) => {
  backend(4, 10, { ...patch, keyInUse: "small", layout: "fill" });
  show();
  expect(await keySizes()).toEqual([
    ["Small", false, false],
    ["Medium", false, false],
    ["Large", true, false],
  ]);
  expect(keySizeLines()).toEqual([
    "Only for Fixed keys: Fill screen sizes keys itself",
    "Your panel fits up to 4 rows × 10 keys",
  ]);
});

/** The lines that explain `Key size`, in order. */
function keySizeLines(): (string | null)[] {
  const group = screen.getByRole("group", { name: "Key size" });
  const ids = group.getAttribute("aria-describedby")?.split(" ") ?? [];
  const lines = ids.map((id) => document.getElementById(id));
  // What describes the group is all that is written under its name.
  expect([...group.querySelectorAll(".settings-window__hints > *")]).toEqual(lines);
  return lines.map((line) => line?.textContent ?? null);
}

const ALL_FIT = SIZES;
const NOT_LARGE: KeySize[] = ["small", "medium"];
const ONLY_SMALL: KeySize[] = ["small"];

// With `Fixed keys`: the size chosen, the ones that fit, the one checked and the line.
const fixedKeys: [KeySize, KeySize[], KeySize, string][] = [
  ["small", ALL_FIT, "small", "The size of every key"],
  ["medium", ALL_FIT, "medium", "The size of every key"],
  ["large", ALL_FIT, "large", "The size of every key"],
  ["small", NOT_LARGE, "small", "Large is too big here"],
  ["medium", NOT_LARGE, "medium", "Large is too big here"],
  ["large", NOT_LARGE, "medium", "Large is too big here. It returns where it fits"],
  ["small", ONLY_SMALL, "small", "Only Small fits here"],
  ["medium", ONLY_SMALL, "small", "Only Small fits here. Medium returns where it fits"],
  ["large", ONLY_SMALL, "small", "Only Small fits here. Large returns where it fits"],
];

test.each(fixedKeys)("with %s chosen and %j that fit, %s is checked: %s", async (keySize, keysThatFit, used, line) => {
  backend(4, 10, { keySize, keyInUse: used, keysThatFit, layout: "fixed" });
  show();
  expect(await keySizes()).toEqual([
    ["Small", used === "small", true],
    ["Medium", used === "medium", keysThatFit.includes("medium")],
    ["Large", used === "large", keysThatFit.includes("large")],
  ]);
  expect(keySizeLines()).toEqual([line, "Your panel fits up to 4 rows × 10 keys"]);
  // It explains, it does not warn.
  expect(screen.queryByRole("alert")).toBeNull();
});

test.each<KeySize>(["small", "medium", "large"])(
  "a template that sets its keys greys the three sizes, with the chosen one checked: %s",
  async (keySize) => {
    backend(2, 7, { keySize, keyInUse: keySize, templateSetsKeys: true, layout: "fixed" });
    show();
    expect(await keySizes()).toEqual([
      ["Small", keySize === "small", false],
      ["Medium", keySize === "medium", false],
      ["Large", keySize === "large", false],
    ]);
    expect(keySizeLines()).toEqual([
      "This template sets its own key size",
      "Your panel fits up to 2 rows × 7 keys",
    ]);
    expect(screen.queryByRole("alert")).toBeNull();

    for (const name of ["Small", "Medium", "Large"]) await userEvent.click(radio(name));
    expect(sizesSent()).toEqual([]);
  },
);

/** The key sizes the view sent, in order. */
function sizesSent(): unknown[] {
  return invokeMock.mock.calls.filter(([command]) => command === "set_key_size").map(([, args]) => args);
}

/** The space bar going down on `input`, which has the focus: true when the view attends it itself. */
function spaceOn(input: HTMLInputElement): boolean {
  act(() => input.focus());
  return !fireEvent.keyDown(input, { key: " ", code: "Space" });
}

test("a size that does not fit cannot be picked", async () => {
  backend(4, 10, { keySize: "medium", keyInUse: "small", keysThatFit: ["small"], layout: "fixed" });
  show();
  await screen.findByText("Only Small fits here. Medium returns where it fits");

  await userEvent.click(radio("Medium"));
  await userEvent.click(radio("Large"));

  expect(sizesSent()).toEqual([]);
  expect(radio("Small").checked).toBe(true);
});

test("another size that fits is picked as always", async () => {
  backend(3, 8, { keySize: "large", keyInUse: "medium", keysThatFit: ["small", "medium"], layout: "fixed" });
  show();
  await screen.findByText("Large is too big here. It returns where it fits");

  await userEvent.click(radio("Small"));

  expect(sizesSent()).toEqual([{ keySize: "small" }]);
  await waitFor(() => expect(keySizeLines()[0]).toBe("Large is too big here"));
  expect(radio("Small").checked).toBe(true);
});

/** The two ways to pick the checked choice again. */
const again: [string, (input: HTMLInputElement) => Promise<void>][] = [
  ["the mouse", (input) => userEvent.click(input)],
  [
    "the space bar",
    async (input) => {
      act(() => input.focus());
      await userEvent.keyboard(" ");
    },
  ],
];

// The size chosen, the ones that fit, the one in use, and the line before and after it is kept.
const kept: [KeySize, KeySize[], KeySize, string, string][] = [
  ["large", ["small"], "small", "Only Small fits here. Large returns where it fits", "Only Small fits here"],
  ["medium", ["small"], "small", "Only Small fits here. Medium returns where it fits", "Only Small fits here"],
  ["large", ["small", "medium"], "medium", "Large is too big here. It returns where it fits", "Large is too big here"],
];

for (const [how, pickAgain] of again) {
  test.each(kept)(`the size in use picked with ${how} becomes the chosen one: %s, of %j`, async (...row) => {
    const [keySize, keysThatFit, used, before, after] = row;
    backend(4, 10, { keySize, keyInUse: used, keysThatFit, layout: "fixed" });
    show();
    await screen.findByText(before);
    const input = radio(used === "small" ? "Small" : "Medium");

    await pickAgain(input);
    expect(sizesSent()).toEqual([{ keySize: used }]);
    await waitFor(() => expect(keySizeLines()[0]).toBe(after));
    expect(input.checked).toBe(true);

    // It is the chosen one now: there is nothing more to send.
    await pickAgain(input);
    expect(sizesSent()).toEqual([{ keySize: used }]);
  });

  test(`the chosen size, in use, picked again with ${how} sends nothing`, async () => {
    backend(3, 8, { keySize: "medium", keyInUse: "medium", layout: "fixed" });
    show();
    await screen.findByText("The size of every key");
    await pickAgain(radio("Medium"));
    expect(sizesSent()).toEqual([]);
  });
}

// A browser makes no click of the space bar on a checked radio, and the tests' keyboard does:
// here only the key goes down.
test("the space bar on the size in use is attended by the view, once", async () => {
  backend(4, 10, { keySize: "large", keyInUse: "small", keysThatFit: ["small"], layout: "fixed" });
  show();
  await screen.findByText("Only Small fits here. Large returns where it fits");

  // No other key does it.
  fireEvent.keyDown(radio("Small"), { key: "Enter", code: "Enter" });
  expect(sizesSent()).toEqual([]);

  // Nor the space bar as it is held, from another control.
  fireEvent.keyDown(radio("Small"), { key: " ", code: "Space", repeat: true });
  expect(sizesSent()).toEqual([]);

  expect(spaceOn(radio("Small"))).toBe(true);
  expect(sizesSent()).toEqual([{ keySize: "small" }]);
  await waitFor(() => expect(keySizeLines()[0]).toBe("Only Small fits here"));
});

test("one row and one key are named in the singular", async () => {
  backend(1, 1);
  show();
  expect(await screen.findByText("Your panel fits up to 1 row × 1 key")).toBeTruthy();
});

test("the mouse box shows the saved choice with its line, and sends a change", async () => {
  backend(3, 8);
  show();
  const box = await screen.findByRole("checkbox", { name: "Keep the mouse off the panel" });
  expect(box).toHaveProperty("checked", true);
  expect(box.getAttribute("aria-describedby")).toBe("mouse-hint");
  // By its id: that of the windows, which came later, may say the same.
  const hint = document.getElementById("mouse-hint");
  expect(hint?.textContent).toBe("Only while the panel is full screen, on a display that is not the main one");

  await userEvent.click(box);

  expect(invokeMock).toHaveBeenCalledWith("set_keep_mouse_off", { on: false });
  await waitFor(() => expect(box).toHaveProperty("checked", false));
});

test("the panel box is over the others, shows the saved choice, and sends a change", async () => {
  backend(3, 8);
  show();
  const box = await screen.findByRole("checkbox", { name: "Show the panel on this PC" });
  const names = screen.getAllByRole("checkbox").map((each) => each.closest("label")?.textContent);
  expect(names[0]).toBe("Show the panel on this PC");
  expect(box).toHaveProperty("checked", true);

  await userEvent.click(box);

  expect(invokeMock).toHaveBeenCalledWith("set_panel_on_screen", { on: false });
  await waitFor(() => expect(box).toHaveProperty("checked", false));
  // The mouse and the windows are other choices, which stay as they were.
  for (const name of ["Keep the mouse off the panel", "Keep windows off the panel"]) {
    expect(screen.getByRole("checkbox", { name })).toHaveProperty("checked", true);
  }
  expect(invokeMock).not.toHaveBeenCalledWith("set_keep_mouse_off", expect.anything());
  expect(invokeMock).not.toHaveBeenCalledWith("set_keep_windows_off", expect.anything());
});

test("with the panel off its box opens unchecked, and every other setting can still be changed", async () => {
  backend(3, 8, { onScreen: false, layout: "fixed" });
  show();
  const box = await screen.findByRole("checkbox", { name: "Show the panel on this PC" });
  expect(box).toHaveProperty("checked", false);
  for (const name of ["Show as", "Sidebar side", "Layout", "Key size"]) {
    expect(screen.getByRole("group", { name })).toBeTruthy();
  }
  // A list, which was a group of buttons.
  const animations = screen.getByRole("combobox", { name: "Animations" });
  for (const control of [animations, ...screen.getAllByRole("checkbox"), ...screen.getAllByRole("radio")]) {
    // With no display there is none to fill.
    if (control.closest("label")?.textContent === "Full screen") continue;
    expect(control, control.closest("label")?.textContent ?? "").toHaveProperty("disabled", false);
  }

  await userEvent.click(screen.getByRole("radio", { name: "Left" }));
  expect(invokeMock).toHaveBeenCalledWith("set_sidebar_side", { side: "left" });
  expect(box).toHaveProperty("checked", false);

  await userEvent.click(box);
  expect(invokeMock).toHaveBeenCalledWith("set_panel_on_screen", { on: true });
  await waitFor(() => expect(box).toHaveProperty("checked", true));
});

test("the windows box is under the mouse one, shows the saved choice with its line, and sends a change", async () => {
  backend(3, 8);
  show();
  const box = await screen.findByRole("checkbox", { name: "Keep windows off the panel" });
  const names = screen.getAllByRole("checkbox").map((each) => each.closest("label")?.textContent);
  // That of the panel itself, which came later, is over both.
  expect(names).toEqual(["Show the panel on this PC", "Keep the mouse off the panel", "Keep windows off the panel"]);
  expect(box).toHaveProperty("checked", true);
  const hint = document.getElementById(box.getAttribute("aria-describedby") ?? "");
  expect(hint?.textContent).toMatch(/full screen/);

  await userEvent.click(box);

  expect(invokeMock).toHaveBeenCalledWith("set_keep_windows_off", { on: false });
  await waitFor(() => expect(box).toHaveProperty("checked", false));
  // The mouse is another choice.
  expect(invokeMock).not.toHaveBeenCalledWith("set_keep_mouse_off", expect.anything());
  expect(screen.getByRole("checkbox", { name: "Keep the mouse off the panel" })).toHaveProperty("checked", true);
});

test("the windows box saved unchecked opens unchecked", async () => {
  backend(3, 8, { keepWindowsOff: false });
  show();
  const box = await screen.findByRole("checkbox", { name: "Keep windows off the panel" });
  expect(box).toHaveProperty("checked", false);

  await userEvent.click(box);

  expect(invokeMock).toHaveBeenCalledWith("set_keep_windows_off", { on: true });
  await waitFor(() => expect(box).toHaveProperty("checked", true));
});

test.each([
  ["quality", "Quality"],
  ["balanced", "Balanced"],
  ["performance", "Performance"],
] as const)("the list of the moving pictures shows the saved choice: %s", async (movingPictures, name) => {
  backend(3, 8, { movingPictures });
  show();
  const list = await screen.findByRole<HTMLSelectElement>("combobox", { name: "Moving pictures" });
  expect([...list.options].map(({ text, value }) => [value, text])).toEqual([
    ["quality", "Quality"],
    ["balanced", "Balanced"],
    ["performance", "Performance"],
  ]);
  expect(list.selectedOptions[0].text).toBe(name);
});

test("the moving pictures are under the animations, and another choice is sent and leaves them", async () => {
  backend(3, 8, { motion: "system" });
  const { onError } = show();
  const list = await screen.findByRole<HTMLSelectElement>("combobox", { name: "Moving pictures" });
  const animations = screen.getByRole<HTMLSelectElement>("combobox", { name: "Animations" });
  expect(animations.compareDocumentPosition(list) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();

  await userEvent.selectOptions(list, "Balanced");

  expect(invokeMock).toHaveBeenCalledWith("set_moving_pictures", { movingPictures: "balanced" });
  await waitFor(() => expect(list.value).toBe("balanced"));
  expect(animations.value).toBe("system");
  expect(invokeMock).not.toHaveBeenCalledWith("set_motion", expect.anything());
  expect(onError).toHaveBeenLastCalledWith(null);
});

test("the sidebar side shows the saved side, and sends another", async () => {
  backend(3, 8);
  show();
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
  show();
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
  show();
  const right = await screen.findByRole("radio", { name: "Right" });
  await waitFor(() => expect(handlers["panel-changed"]).toBeDefined());
  const before = reads();

  saved = { ...saved, sidebarSide: "left" };
  await act(async () => emit("panel-changed"));

  expect(reads()).toBe(before + 1);
  await waitFor(() => expect(screen.getByRole("radio", { name: "Left" })).toHaveProperty("checked", true));
  expect(right).toHaveProperty("checked", false);
});

/** Holds back what the backend answers to `command` from now on: each one is let go, in any order, with its place. */
function holdBack(command: string): (() => void)[] {
  const answers = invokeMock.getMockImplementation()!;
  const held: (() => void)[] = [];
  invokeMock.mockImplementation((asked, args) => {
    const answer = answers(asked, args);
    if (asked !== command) return answer;
    return new Promise((resolve) => held.push(() => resolve(answer)));
  });
  return held;
}

test("settings read before a change and answered after it do not undo what is shown", async () => {
  backend(3, 8);
  show();
  const list = await screen.findByRole<HTMLSelectElement>("combobox", { name: "Moving pictures" });
  await waitFor(() => expect(handlers["panel-changed"]).toBeDefined());
  const held = holdBack("display_settings");
  await act(async () => emit("panel-changed"));
  expect(held).toHaveLength(1);

  await userEvent.selectOptions(list, "Balanced");
  await waitFor(() => expect(list.value).toBe("balanced"));
  await act(async () => held[0]());

  expect(list.value).toBe("balanced");
  // What changed elsewhere meanwhile is not lost: they are read again.
  expect(held).toHaveLength(2);
  saved = { ...saved, sidebarSide: "left" };
  await act(async () => emit("settings-changed"));
  await act(async () => held.slice(1).forEach((letGo) => letGo()));
  expect(list.value).toBe("balanced");
  expect(screen.getByRole("radio", { name: "Left" })).toHaveProperty("checked", true);
});

test("the answer to a change that comes after that of a later one is not shown", async () => {
  backend(3, 8);
  show();
  const list = await screen.findByRole<HTMLSelectElement>("combobox", { name: "Moving pictures" });
  const held = holdBack("set_moving_pictures");
  await userEvent.selectOptions(list, "Balanced");
  await userEvent.selectOptions(list, "Performance");
  expect(held).toHaveLength(2);

  await act(async () => held[1]());
  expect(list.value).toBe("performance");
  await act(async () => held[0]());

  expect(list.value).toBe("performance");
});

/** What the window listens to: the settings and the miniature of the panel, each on its own. */
const LISTENED = ["panel-changed", "panel-changed", "panel-readings", "settings-changed", "settings-changed"];

test("stops listening on unmount", async () => {
  backend(3, 8);
  const { unmount } = show();
  await screen.findByRole("checkbox", { name: "Keep the mouse off the panel" });
  await waitFor(() => expect(listenMock.mock.calls.map(([event]) => event).sort()).toEqual(LISTENED));
  await act(async () => {});
  unmount();
  expect(unlisten).toHaveBeenCalledTimes(5);
});

test("stops listening when unmounted before listen resolves", async () => {
  backend(3, 8);
  const resolvers: ((fn: () => void) => void)[] = [];
  listenMock.mockImplementation(
    () => new Promise((resolve) => resolvers.push(resolve as (fn: () => void) => void)),
  );
  const { unmount } = show();
  // The miniature comes with the settings.
  await waitFor(() => expect(resolvers).toHaveLength(5));
  unmount();
  expect(unlisten).not.toHaveBeenCalled();
  await act(async () => resolvers.forEach((resolve) => resolve(unlisten)));
  expect(unlisten).toHaveBeenCalledTimes(5);
});

// Where the panel goes. What is saved: the display checked in the map, how it is shown, and the
// line under the map.
const savedPlaces: [string, Partial<DisplaySettings>, string, string, string][] = [
  ["nothing chosen", { monitor: null, fullScreen: false }, MAIN, "Window", "Window on DISPLAY1"],
  // Without a display, `fullScreen` means nothing: the panel is a window.
  ["nothing chosen, in full screen", { monitor: null, fullScreen: true }, MAIN, "Window", "Window on DISPLAY1"],
  ["the main display", { monitor: DISPLAY1, fullScreen: false }, MAIN, "Window", "Window on DISPLAY1"],
  ["all the main display", { monitor: DISPLAY1, fullScreen: true }, MAIN, "Full screen", "Full screen on DISPLAY1"],
  ["another display", { monitor: DISPLAY2, fullScreen: false }, TOUCH, "Window", "Window on DISPLAY2"],
  ["all of another display", { monitor: DISPLAY2, fullScreen: true }, TOUCH, "Full screen", "Full screen on DISPLAY2"],
];

test.each(savedPlaces)("shows what was saved: %s", async (_, patch, display, mode, line) => {
  backend(3, 8, patch, threeDisplays);
  show();
  expect(await checkedIn("Where the panel goes")).toEqual([display]);
  expect(await checkedIn("Show as")).toEqual([mode]);
  expect(screen.getByText(line)).toBeTruthy();
  expect(screen.queryByText(/No template fits|not connected/)).toBeNull();
});

test("the panel's window is drawn in the scale of its display", async () => {
  backend(3, 8, { monitor: DISPLAY2 }, threeDisplays.map((display) => ({ ...display, width: 1800, height: 900, scale: 1.5 })));
  show();
  await screen.findByRole("group", { name: "Where the panel goes" });
  // 900 × 300 at 100,100, half as large again.
  const { left, top, width, height } = document.querySelector<HTMLElement>(".display-map__window")!.style;
  expect([left, top, width, height].map((share) => Number(parseFloat(share).toFixed(2)))).toEqual([8.33, 16.67, 75, 50]);
});

const picks: [string, Partial<DisplaySettings>, string, unknown][] = [
  ["a display, as a window", { monitor: null }, TOUCH, { monitor: DISPLAY2, fullScreen: false }],
  ["a display, in full screen", { monitor: DISPLAY2, fullScreen: true }, SIDE, { monitor: DISPLAY3, fullScreen: true }],
  // Full screen without a display was a window all along.
  ["a display, from nothing chosen", { monitor: null, fullScreen: true }, TOUCH, { monitor: DISPLAY2, fullScreen: false }],
  // The window on the main display follows it if Windows makes another one the main.
  ["the main display, as a window", { monitor: DISPLAY2 }, MAIN, { monitor: null, fullScreen: false }],
  [
    "the main display, in full screen",
    { monitor: DISPLAY2, fullScreen: true },
    MAIN,
    { monitor: DISPLAY1, fullScreen: true },
  ],
  ["full screen on another display", { monitor: DISPLAY2 }, "Full screen", { monitor: DISPLAY2, fullScreen: true }],
  ["full screen on the main display", { monitor: null }, "Full screen", { monitor: DISPLAY1, fullScreen: true }],
  [
    "the window on another display",
    { monitor: DISPLAY2, fullScreen: true },
    "Window",
    { monitor: DISPLAY2, fullScreen: false },
  ],
  [
    "the window on the main display",
    { monitor: DISPLAY1, fullScreen: true },
    "Window",
    { monitor: null, fullScreen: false },
  ],
  // Kept, it stops being the window of that display: it follows the main one.
  ["the window it already has on the main display", { monitor: DISPLAY1 }, "Window", { monitor: null, fullScreen: false }],
];

test.each(picks)("picking %s saves it", async (_, patch, choice, sent) => {
  backend(3, 8, patch, threeDisplays);
  show();
  await screen.findByRole("group", { name: "Where the panel goes" });

  await userEvent.click(radio(choice));

  expect(lastPlace()).toEqual(sent);
  await waitFor(() => expect(radio(choice).checked).toBe(true));
});

test("full screen on the main display, picked again, sends nothing", async () => {
  backend(3, 8, { monitor: DISPLAY1, fullScreen: true }, threeDisplays);
  show();
  await screen.findByText("Full screen on DISPLAY1");

  await userEvent.click(radio("Full screen"));

  expect(lastPlace()).toBeUndefined();
  expect(radio("Full screen").checked).toBe(true);
});

test("the line under the map says where the panel is after each change", async () => {
  backend(3, 8, {}, threeDisplays);
  show();
  await screen.findByText("Window on DISPLAY1");

  await userEvent.click(radio(TOUCH));
  expect(await screen.findByText("Window on DISPLAY2")).toBeTruthy();
  await userEvent.click(radio("Full screen"));
  expect(await screen.findByText("Full screen on DISPLAY2")).toBeTruthy();
  expect(screen.queryByText("Window on DISPLAY2")).toBeNull();
});

test("a panel on no known display is said to be on the main one", async () => {
  backend(3, 8, { placed: { monitor: null, fullScreen: false } }, threeDisplays);
  show();
  expect(await screen.findByText("Window on DISPLAY1")).toBeTruthy();
});

test("without a main display, the first one stands for it", async () => {
  backend(3, 8, {}, threeDisplays.map((display) => ({ ...display, primary: false })));
  show();
  expect(await screen.findByText("Window on DISPLAY2")).toBeTruthy();
  expect(radio(TOUCH).checked).toBe(true);
});

// The saved display is not connected.
const DISPLAY9 = "\\\\.\\DISPLAY9";
const UNTIL_BACK = "The panel is a window on the main display until it is back.";

test.each([
  ["full screen", true, "Full screen"],
  ["a window", false, "Window"],
])("a saved display that is missing is kept and said, saved as %s", async (_, fullScreen, mode) => {
  backend(3, 8, { monitor: DISPLAY9, fullScreen }, threeDisplays);
  show();
  const missing = await screen.findByRole<HTMLInputElement>("radio", { name: "DISPLAY9 · not connected" });
  expect(missing.checked).toBe(true);
  expect(missing.disabled).toBe(true);
  expect(screen.getByText(UNTIL_BACK)).toBeTruthy();
  expect(screen.getByText("Window on DISPLAY1")).toBeTruthy();
  // No connected display is taken for the choice.
  expect([MAIN, TOUCH, SIDE].map((name) => radio(name).checked)).toEqual([false, false, false]);
  expect(await checkedIn("Show as")).toEqual([mode]);
  expect(radio("Full screen").disabled).toBe(true);
  expect(radio("Window").disabled).toBe(false);
  expect(screen.queryByText(/No template fits/)).toBeNull();
  // Nothing is sent by looking.
  expect(lastPlace()).toBeUndefined();
});

test.each([true, false])(
  "with the saved display missing, Window gives it up for the main one (full screen: %s)",
  async (fullScreen) => {
    backend(3, 8, { monitor: DISPLAY9, fullScreen }, threeDisplays);
    show();
    await screen.findByText(UNTIL_BACK);

    // Also when it is the one already checked.
    await userEvent.click(radio("Window"));

    await waitFor(() => expect(lastPlace()).toEqual({ monitor: null, fullScreen: false }));
    await waitFor(() => expect(screen.queryByText(UNTIL_BACK)).toBeNull());
    expect(await checkedIn("Where the panel goes")).toEqual([MAIN]);
  },
);

test.each<[string, Partial<DisplaySettings>]>([
  ["the saved display is missing", { monitor: DISPLAY9 }],
  ["it is the main display's", { monitor: DISPLAY1 }],
])("the space bar on the checked Window gives the display up when %s", async (_, patch) => {
  backend(3, 8, { ...patch, fullScreen: false }, threeDisplays);
  show();
  await screen.findByText("Window on DISPLAY1");
  expect(radio("Window").checked).toBe(true);

  expect(spaceOn(radio("Window"))).toBe(true);

  const places = invokeMock.mock.calls.filter(([command]) => command === "set_display_settings");
  expect(places.map(([, args]) => args)).toEqual([{ monitor: null, fullScreen: false }]);
  await waitFor(async () => expect(await checkedIn("Where the panel goes")).toEqual([MAIN]));
});

test("the space bar on a checked Window with nothing to give up sends nothing", async () => {
  backend(3, 8, { monitor: DISPLAY2, fullScreen: false }, threeDisplays);
  show();
  await screen.findByText("Window on DISPLAY2");
  spaceOn(radio("Window"));
  expect(lastPlace()).toBeUndefined();
});

test("with the saved display missing, another display takes the panel as a window", async () => {
  backend(3, 8, { monitor: DISPLAY9, fullScreen: true }, threeDisplays);
  show();
  await screen.findByText(UNTIL_BACK);

  await userEvent.click(radio(TOUCH));

  expect(lastPlace()).toEqual({ monitor: DISPLAY2, fullScreen: false });
  expect(await screen.findByText("Window on DISPLAY2")).toBeTruthy();
  expect(screen.queryByText(UNTIL_BACK)).toBeNull();
  expect(screen.queryByRole("radio", { name: "DISPLAY9 · not connected" })).toBeNull();
});

test("a display unplugged while the settings are open is said to be missing", async () => {
  backend(3, 8, { monitor: DISPLAY2, fullScreen: true }, threeDisplays);
  show();
  await screen.findByText("Full screen on DISPLAY2");
  await waitFor(() => expect(handlers["settings-changed"]).toBeDefined());

  displays = threeDisplays.slice(1);
  saved = { ...saved, placed: placedNow() };
  await act(async () => emit("settings-changed"));

  expect(await screen.findByText(UNTIL_BACK)).toBeTruthy();
  expect(screen.getByRole("radio", { name: "DISPLAY2 · not connected" })).toBeTruthy();
  expect(screen.queryByRole("radio", { name: TOUCH })).toBeNull();
  expect(screen.getByText("Window on DISPLAY1")).toBeTruthy();
});

const onMain = { monitor: DISPLAY1, fullScreen: false };

test.each<[string, Partial<DisplaySettings>, string | null]>([
  ["another display", { monitor: DISPLAY2, fullScreen: true, placed: onMain }, "DISPLAY2"],
  ["the main display in full screen", { monitor: DISPLAY1, fullScreen: true, placed: onMain }, "DISPLAY1"],
  // The window on the main display always fits, and what is where it was asked is not said.
  ["nothing chosen", { monitor: null, fullScreen: true, placed: onMain }, null],
  ["the display it is on", { monitor: DISPLAY2, fullScreen: true }, null],
])("a panel that is not where it was saved says why: %s", async (_, patch, name) => {
  backend(3, 8, patch, threeDisplays);
  show();
  await screen.findByRole("group", { name: "Where the panel goes" });
  if (name === null) {
    expect(screen.queryByText(/No template fits/)).toBeNull();
    return;
  }
  expect(screen.getByText(`No template fits ${name}. The panel is a window on the main display.`)).toBeTruthy();
  expect(screen.getByText("Window on DISPLAY1")).toBeTruthy();
  // The choice is kept.
  expect(await checkedIn("Show as")).toEqual(["Full screen"]);
});

test("a main display without a name takes the window and not the full screen", async () => {
  const [touch, main] = threeDisplays;
  backend(3, 8, { monitor: DISPLAY2 }, [touch, { ...main, id: null, name: "Display 2" }]);
  show();
  const unnamed = await screen.findByRole<HTMLInputElement>("radio", { name: "Display 2, 2560 × 1440, main display" });
  expect(unnamed.disabled).toBe(false);

  await userEvent.click(unnamed);

  expect(lastPlace()).toEqual({ monitor: null, fullScreen: false });
  await waitFor(() => expect(unnamed.checked).toBe(true));
  expect(radio("Full screen").disabled).toBe(true);
});

/** The panel drawn small under the map, or null. */
const miniature = (container: HTMLElement) =>
  container.querySelector<HTMLElement>(".settings-window__map .panel-miniature .panel");

test("the panel is drawn small under the line that says where it is", async () => {
  backend(3, 8, {}, threeDisplays);
  const { container } = show();
  await waitFor(() => expect(miniature(container)?.textContent).toContain("Volume up"));
  const line = screen.getByText("Window on DISPLAY1");
  expect(line.compareDocumentPosition(miniature(container)!) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
});

test("a panel that cannot be drawn leaves the settings as they are, and says nothing", async () => {
  backend(3, 8, {}, threeDisplays);
  const answer = invokeMock.getMockImplementation()!;
  invokeMock.mockImplementation((command, args, options) =>
    command === "render_state" ? Promise.reject("poisoned lock") : answer(command, args, options),
  );
  const { container, onError } = show();
  await screen.findByRole("group", { name: "Where the panel goes" });
  await waitFor(() => expect(invokeMock).toHaveBeenCalledWith("render_state"));
  await act(async () => {});

  expect(container.querySelector(".panel")).toBeNull();
  expect(onError).not.toHaveBeenCalledWith(expect.anything());
  expect(screen.queryByText(/poisoned lock/)).toBeNull();
  await userEvent.click(radio(TOUCH));
  expect(await screen.findByText("Window on DISPLAY2")).toBeTruthy();
});

/** As Rust refuses a change, and as Tauri itself does, with only a text. */
test.each<[string, unknown, Reason]>([
  ["a reason and its original", { message: "no cabe", original: "too big" }, { message: "no cabe", original: "too big" }],
  ["only a text", "`big` does not fit this display", { message: "`big` does not fit this display", original: null }],
])("a refusal with %s is told, and any pick takes it back", async (_, refusal, told) => {
  backend(3, 8, {}, threeDisplays);
  const answer = invokeMock.getMockImplementation()!;
  invokeMock.mockImplementation((command, args, options) =>
    command === "set_display_settings" ? Promise.reject(refusal) : answer(command, args, options),
  );
  const { onError } = show();
  await screen.findByRole("group", { name: "Where the panel goes" });

  await userEvent.click(radio(TOUCH));
  await waitFor(() => expect(onError).toHaveBeenLastCalledWith(told));
  // Everything stays as it was.
  expect(await checkedIn("Where the panel goes")).toEqual([MAIN]);
  expect(screen.getByText("Window on DISPLAY1")).toBeTruthy();

  // The choice already checked is an answer too, though it sends nothing.
  await userEvent.click(radio("Fill screen"));
  expect(onError).toHaveBeenLastCalledWith(null);
  expect(invokeMock).not.toHaveBeenCalledWith("set_layout", expect.anything());
});

// In another language.

/**
 * What a template's colours fall short of: a ratio that is cut, as in the card of a button, and others that are
 * whole. It was rounded, and one of 4.49 was said as the 4.5 it takes.
 */
const SHORT = [
  { component: "danger_key", tone: "danger", foreground: "text", background: "key", ratio: 4.49, required: 4.5 },
  { component: null, tone: null, foreground: "border", background: "panel", ratio: 2, required: 3 },
  { component: "slot", tone: null, foreground: "text", background: "key", ratio: 12.34, required: 14.5 },
];

/** The mark between a number and its decimals where each language is spoken. */
const DECIMAL_MARKS: Record<UiLanguage, "." | ","> = {
  en: ".",
  es: ",",
  "pt-BR": ",",
  fr: ",",
  de: ",",
  pl: ",",
  ru: ",",
  "zh-Hans": ".",
  ja: ".",
  ko: ".",
};

test.each(Object.keys(CATALOGUES) as UiLanguage[])("a contrast is written with the decimals of %s", (language) => {
  render(
    <TextsProvider language={language}>
      <ContrastProblems heading="Contrast" failures={SHORT} />
    </TextsProvider>,
  );
  const lines = screen.getAllByRole("listitem").map((line) => line.textContent);
  // The ratio, always with one decimal, and the one it needs, with those it has.
  const mark = DECIMAL_MARKS[language];
  expect(lines.map((line) => line.match(/[\d.,]*\d/g))).toEqual([
    [`4${mark}4`, "1", `4${mark}5`, "1"],
    [`2${mark}0`, "1", "3", "1"],
    [`12${mark}3`, "1", `14${mark}5`, "1"],
  ]);
});

/** `Template check` in `language`, for a template in `languages`: its texts, a line each. */
async function languagesChecked(language: UiLanguage, region: string, languages: LanguageCheck[]) {
  backend(3, 8);
  const answer = invokeMock.getMockImplementation()!;
  invokeMock.mockImplementation((command, args) =>
    command === "template_checks" ? Promise.resolve({ contrast: [], languages, widgets: [] }) : answer(command, args),
  );
  render(
    <TextsProvider language={language}>
      <SettingsView onError={() => {}} />
    </TextsProvider>,
  );
  const check = await screen.findByRole("region", { name: region });
  return {
    said: [...check.querySelectorAll("p")].map((line) => line.textContent),
    lacks: within(check)
      .queryAllByRole("listitem")
      .map((line) => line.textContent),
  };
}

const IN_FIVE: LanguageCheck[] = [
  { tag: "de", missing: 1 },
  { tag: "en", missing: 0 },
  { tag: "es", missing: 0 },
  { tag: "fr", missing: 12 },
  { tag: "pt-BR", missing: 0 },
];

test("the template check says the languages of the template, and what each one lacks", async () => {
  expect(await languagesChecked("en", "Template check", IN_FIVE)).toEqual({
    said: ["No contrast problems", "Languages: German, English, Spanish, French, Brazilian Portuguese"],
    lacks: ["German: 1 text missing", "French: 12 texts missing"],
  });
});

test("the template check says the languages in the one of Plinth", async () => {
  expect(await languagesChecked("es", "Revisión de la plantilla", IN_FIVE)).toEqual({
    said: ["Sin problemas de contraste", "Idiomas: alemán, inglés, español, francés, portugués de Brasil"],
    lacks: ["alemán: falta 1 texto", "francés: faltan 12 textos"],
  });
});

test("a template that says no language has no line for them", async () => {
  expect(await languagesChecked("en", "Template check", [])).toEqual({ said: ["No contrast problems"], lacks: [] });
});

/** What the review of the template says in `language` with `widgets` wrong, its contrast problems and its languages. */
async function widgetsChecked(language: UiLanguage, widgets: WidgetCheck[], contrast: typeof SHORT = [], moreWidgets?: number) {
  backend(3, 8);
  const answer = invokeMock.getMockImplementation()!;
  const languages: LanguageCheck[] = [{ tag: "es", missing: 0 }];
  invokeMock.mockImplementation((command, args) =>
    command === "template_checks" ? Promise.resolve({ contrast, languages, widgets, moreWidgets }) : answer(command, args),
  );
  const { unmount } = render(
    <TextsProvider language={language}>
      <SettingsView onError={() => {}} />
    </TextsProvider>,
  );
  const check = await screen.findByRole("region", { name: CATALOGUES[language].settings.check.title });
  const lines = within(check)
    .queryAllByRole("listitem")
    .map((line) => line.textContent ?? "");
  const said = check.textContent ?? "";
  unmount();
  return { lines, said };
}

const METER = "performance-meter";

/** One of each thing that can be wrong, with what its line has to have: what the author looks for in the file. */
const WIDGETS_WRONG: [WidgetCheck, string[]][] = [
  [{ widget: METER, kind: "notRead" }, ["widget.yaml"]],
  [{ widget: METER, kind: "notYaml" }, ["widget.yaml"]],
  [{ widget: METER, kind: "tooLarge" }, ["widget.yaml", "64"]],
  [{ widget: METER, kind: "unknownVersion" }, ["version"]],
  [{ widget: METER, kind: "tooMany" }, ["16"]],
  [{ widget: METER, kind: "unknownKey", at: "colours" }, ["colours"]],
  [{ widget: METER, kind: "unknownLook", look: "sonar" }, ["sonar"]],
  [{ widget: METER, kind: "unknownPart", look: "radar", part: "sinal" }, ["radar", "sinal"]],
  [{ widget: METER, kind: "unknownSetting", setting: "cpu_wran" }, ["cpu_wran"]],
  [{ widget: METER, kind: "wrongKind", at: "radar.turn" }, ["radar.turn"]],
  [{ widget: METER, kind: "outOfRange", at: "radar.turn" }, ["radar.turn"]],
  [{ widget: METER, kind: "imageNotRead", at: "radar.turn" }, ["radar.turn"]],
  [{ widget: METER, kind: "crossed", at: "cpu_warn" }, ["cpu_warn"]],
  [{ widget: "my-clock", kind: "missing", button: "time" }, ["time"]],
  [{ widget: METER, kind: "contrast", look: "gauge", part: "fill", level: "ok", ratio: 1.96, required: 3 }, ["gauge", "fill"]],
  [{ widget: METER, kind: "contrast", look: "gauge", part: "fill", level: "warn", ratio: 1.96, required: 3 }, ["gauge", "fill"]],
  [{ widget: METER, kind: "contrast", look: "gauge", part: "fill", level: "alarm", ratio: 1.96, required: 3 }, ["gauge", "fill"]],
  [{ widget: METER, kind: "overImage", look: "gauge" }, ["gauge"]],
];

test.each(Object.keys(CATALOGUES) as UiLanguage[])("what is wrong with a widget is said in %s, a line each", async (language) => {
  const { lines } = await widgetsChecked(language, WIDGETS_WRONG.map(([wrong]) => wrong));
  expect(lines).toHaveLength(WIDGETS_WRONG.length);
  WIDGETS_WRONG.forEach(([{ widget, kind }, names], i) => {
    for (const name of [widget, ...names]) expect(lines[i], `${kind} says ${name}`).toContain(name);
  });
  // Each says another thing, the levels too.
  expect(new Set(lines).size).toBe(lines.length);
  // The ratio as that of any other pair: cut, and with the decimals of the language.
  const mark = DECIMAL_MARKS[language];
  for (const line of lines.filter((_, i) => WIDGETS_WRONG[i][0].kind === "contrast")) {
    expect(line).toContain(`1${mark}9:1`);
    expect(line).toMatch(/[^\d.,]3:1/);
  }
  if (language === "en") return;
  const english = (await widgetsChecked("en", WIDGETS_WRONG.map(([wrong]) => wrong))).lines;
  lines.forEach((line, i) => expect(line, "in its own language").not.toBe(english[i]));
});

test("what a widget does not have is a whole sentence in Spanish", async () => {
  const { lines } = await widgetsChecked("es", [{ widget: METER, kind: "unknownPart", look: "radar", part: "sinal" }]);
  expect(lines).toEqual(["performance-meter: radar no tiene «sinal»"]);
});

test("the widgets are in the same list as the contrast of the template, after it", async () => {
  const { none } = CATALOGUES.en.settings.check;
  const contrast: WidgetCheck = { widget: METER, kind: "contrast", look: "gauge", part: "fill", level: "ok", ratio: 1, required: 3 };
  const both = await widgetsChecked("en", [contrast], SHORT);
  expect(both.lines).toHaveLength(SHORT.length + 1);
  expect(both.lines[0]).toContain("danger_key");
  expect(both.lines.at(-1)).toContain("performance-meter");
  expect(both.said).not.toContain(none);

  // A colour of a widget that is not told from its key is a contrast problem; another thing of it is not.
  const own = await widgetsChecked("en", [contrast]);
  expect(own.lines).toHaveLength(1);
  expect(own.said).not.toContain(none);
  const other = await widgetsChecked("en", [{ widget: METER, kind: "notYaml" }]);
  expect(other.lines).toHaveLength(1);
  expect(other.said).toContain(none);
  const nothing = await widgetsChecked("en", []);
  expect(nothing.lines).toEqual([]);
  expect(nothing.said).toContain(none);
});

test("a contrast that falls short is a whole sentence in Spanish", () => {
  render(
    <TextsProvider language="es">
      <ContrastProblems heading="Contraste" failures={SHORT} />
    </TextsProvider>,
  );
  expect(screen.getAllByRole("listitem").map((line) => line.textContent)).toEqual([
    "danger_key · text sobre key · 4,4:1 (necesita 4,5:1)",
    "tema · border sobre panel · 2,0:1 (necesita 3:1)",
    "slot · text sobre key · 12,3:1 (necesita 14,5:1)",
  ]);
});

/** The view in `language`. */
const speaking = (language: UiLanguage) => (
  <TextsProvider language={language}>
    <SettingsView onError={() => {}} />
  </TextsProvider>
);

test.each([
  [3, 8, "Máximo: 3 filas × 8 teclas"],
  [1, 8, "Máximo: 1 fila × 8 teclas"],
  [3, 1, "Máximo: 3 filas × 1 tecla"],
  [1, 1, "Máximo: 1 fila × 1 tecla"],
])("%i by %i keys are counted in Spanish", async (rows, cols, line) => {
  backend(rows, cols);
  render(speaking("es"));
  await waitFor(() => expect(document.getElementById("fit-hint")?.textContent).toBe(line));
});

test("another language changes what the settings say, and not where the focus is", async () => {
  backend(3, 8, { monitor: DISPLAY2, layout: "fixed" }, threeDisplays);
  const { rerender } = render(speaking("en"));
  await screen.findByText("Window on DISPLAY2");
  const controls = () => [...document.querySelectorAll<HTMLInputElement>("input, select")];
  const before = controls();
  // Three displays, nine choices, the mouse, the windows, the panel itself, the list of the animations, which
  // were three choices more, and that of the moving pictures.
  expect(before).toHaveLength(17);
  const state = ({ checked, value }: HTMLInputElement) => [checked, value];
  const chosen = before.map(state);

  for (const [english, spanish] of [
    ["Window", "Ventana"],
    ["Medium", "Mediano"],
  ]) {
    act(() => radio(english).focus());
    rerender(speaking("es"));
    expect(document.activeElement).toBe(radio(spanish));
    expect(screen.queryByRole("radio", { name: english })).toBeNull();
    rerender(speaking("en"));
    expect(document.activeElement).toBe(radio(english));
  }
  const list = (name: string) => screen.getByRole<HTMLSelectElement>("combobox", { name });
  const names = (name: string) => [...list(name).options].map(({ text }) => text);
  act(() => list("Animations").focus());
  rerender(speaking("es"));
  expect(document.activeElement).toBe(list("Animaciones"));
  expect(names("Animaciones")).toEqual(["Siempre", "Según Windows", "Reducir movimiento"]);
  rerender(speaking("en"));
  expect(document.activeElement).toBe(list("Animations"));
  expect(names("Animations")).toEqual(["Always animate", "Follow Windows", "Reduce motion"]);
  expect(names("Moving pictures")).toEqual(["Quality", "Balanced", "Performance"]);

  rerender(speaking("es"));
  expect(screen.getByText("Ventana en DISPLAY2")).toBeTruthy();
  expect(names("Dibujos en movimiento")).toEqual(["Calidad", "Equilibrado", "Rendimiento"]);
  // The very same controls: none was made again for its new name.
  expect(controls().map((control, index) => control === before[index])).toEqual(before.map(() => true));
  expect(controls().map(state)).toEqual(chosen);
});

test.each<[UiLanguage, string, string]>([
  ["en", "and 1 more", "and 37 more"],
  ["es", "y 1 más", "y 37 más"],
  ["fr", "et 1 autre", "et 37 autres"],
  ["de", "und 1 weiterer", "und 37 weitere"],
])("after the first of a long list of what is wrong it says how many are left: %s", async (language, one, many) => {
  const wrong: WidgetCheck[] = Array.from({ length: 50 }, (_, n) => ({ widget: METER, kind: "unknownSetting", setting: `no_${n}` }));
  const linesWith = async (moreWidgets?: number) => (await widgetsChecked(language, wrong, [], moreWidgets)).lines;
  const all = await linesWith();
  expect(all).toHaveLength(50);
  expect(await linesWith(1)).toEqual([...all, one]);
  expect(await linesWith(37)).toEqual([...all, many]);
});
