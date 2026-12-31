import { invoke } from "@tauri-apps/api/core";
import { fireEvent, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, expect, test, vi } from "vitest";

import type { ComponentDto, KeyGrid } from "../adapters/panelApi";
import type { DragGuard } from "../dragGuard";
import { usePanelStore } from "../store/panelStore";
import { appComponent, component, inRow, spanning } from "../testing/views";
import { TextsProvider } from "../texts";
import { PageView } from "./PageView";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));

/** Every drag guard made, in order: the first one of a page is the one it keeps. */
const guards = vi.hoisted(() => [] as DragGuard[]);

vi.mock("../dragGuard", async (importOriginal) => {
  const real = await importOriginal<typeof import("../dragGuard")>();
  return {
    createDragGuard: (...args: Parameters<typeof real.createDragGuard>) => {
      const guard = real.createDragGuard(...args);
      guards.push(guard);
      return guard;
    },
  };
});

const invokeMock = vi.mocked(invoke);

beforeEach(() => {
  invokeMock.mockReset();
  guards.length = 0;
  usePanelStore.setState(usePanelStore.getInitialState(), true);
});

/** The keys the backend says fit the page area: `Medium` keys in the 900×300 window, with `Fixed keys`. */
const MEDIUM_GRID: KeyGrid = { cols: 8, rows: 3, keySize: 80, mode: "fixed" };

function showing(components: ComponentDto[], rows: number, cols: number, grid = MEDIUM_GRID) {
  return render(
    <PageView
      page={{ components, rows, cols }}
      viewKey="root/p0"
      generation={1}
      change="none"
      grid={grid}
      canSwipe
      transitionMs={200}
      motion="always"
      locked={false}
      mouseGuard
    />,
  );
}

/** The grid cells a button covers, as CSS lines: from one more than its `row` and `col`, over its spans. */
function cellOf(name: string): [string, string] {
  const button = screen.getByRole("button", { name });
  return [button.style.gridRow, button.style.gridColumn];
}

test("places each button in its grid cell", () => {
  showing(
    [...inRow([component("a"), component("b"), component("c")]), component("d", "d", { row: 1, col: 2 })],
    2,
    3,
  );
  expect(cellOf("a")).toEqual(["1 / span 1", "1 / span 1"]);
  expect(cellOf("b")).toEqual(["1 / span 1", "2 / span 1"]);
  expect(cellOf("c")).toEqual(["1 / span 1", "3 / span 1"]);
  expect(cellOf("d")).toEqual(["2 / span 1", "3 / span 1"]);
});

test("places a spanning button across its cells", () => {
  showing(
    [
      spanning(component("tall"), 2, 1),
      spanning(component("wide", "wide", { row: 0, col: 1 }), 1, 3),
      spanning(component("big", "big", { row: 1, col: 1 }), 4, 10),
    ],
    5,
    11,
  );
  expect(cellOf("tall")).toEqual(["1 / span 2", "1 / span 1"]);
  expect(cellOf("wide")).toEqual(["1 / span 1", "2 / span 3"]);
  expect(cellOf("big")).toEqual(["2 / span 4", "2 / span 10"]);
});

test("sizes the grid from the page", () => {
  // A page larger than the keys that fit gets a track for each of its rows
  // and columns, still of the key's size, so no button falls off the grid.
  const { container } = showing([spanning(component("big"), 4, 10)], 4, 10);
  const surface = container.querySelector<HTMLElement>(".page-surface");
  expect(surface?.style.gridTemplateRows).toBe("repeat(4, 80px)");
  expect(surface?.style.gridTemplateColumns).toBe("repeat(10, 80px)");
});

test("places buttons on fixed square keys", () => {
  const { container } = showing(inRow([component("a"), component("b"), component("c")]), 1, 3);
  const surface = container.querySelector<HTMLElement>(".page-surface");
  expect(surface?.style.gridTemplateColumns).toBe("repeat(8, 80px)");
  expect(surface?.style.gridTemplateRows).toBe("repeat(3, 80px)");
  // The keys sit together in the middle of the page area.
  expect(surface?.style.justifyContent).toBe("center");
  expect(surface?.style.alignContent).toBe("center");
  // The key's side, for the icon in it.
  expect(surface?.style.getPropertyValue("--rt-key-size")).toBe("80px");
});

/** The cell of each empty slot, as `row|col` grid lines. */
function slotCells(container: HTMLElement): string[] {
  const slots = [...container.querySelectorAll<HTMLElement>(".plinth-slot")];
  for (const slot of slots) expect(slot.getAttribute("aria-hidden")).toBe("true");
  return slots.map((slot) => `${slot.style.gridRow}|${slot.style.gridColumn}`);
}

test("fills the cells without a button with empty slots", () => {
  const { container } = showing(inRow([component("a"), component("b")]), 1, 2);
  // 8×3 = 24 cells, two of them with a button.
  const cells = slotCells(container);
  expect(cells).toHaveLength(22);
  expect(new Set(cells).size).toBe(22);
  expect(cells).not.toContain("1 / span 1|1 / span 1");
  expect(cells).not.toContain("1 / span 1|2 / span 1");
  expect(cells).toContain("1 / span 1|3 / span 1");
  expect(cells).toContain("3 / span 1|8 / span 1");
  // The slots are not buttons.
  expect(screen.getAllByRole("button")).toHaveLength(2);
});

test("a spanning button leaves no slot under any of its cells", () => {
  const { container } = showing([component("a"), spanning(component("b", "b", { row: 1, col: 3 }), 2, 2)], 3, 5);
  // `a` covers one cell and `b` four: rows 2–3 of columns 4–5.
  const cells = slotCells(container);
  expect(cells).toHaveLength(19);
  for (const covered of ["2|4", "2|5", "3|4", "3|5"]) {
    const [row, col] = covered.split("|");
    expect(cells).not.toContain(`${row} / span 1|${col} / span 1`);
  }
  expect(cells).toContain("1 / span 1|4 / span 1");
});

/** `Small` keys, 64px, in the 900×300 window, with `Fill screen`. */
const FILL_GRID: KeyGrid = { cols: 10, rows: 3, keySize: 64, mode: "fill" };

/** A page of 3 columns and 2 rows: `a`, `b` and `c` in the first row, `d` under `c`. */
const THREE_BY_TWO = [...inRow([component("a"), component("b"), component("c")]), component("d", "d", { row: 1, col: 2 })];

test("fill mode stretches the page grid", () => {
  const { container } = showing(THREE_BY_TWO, 2, 3, FILL_GRID);
  const surface = container.querySelector<HTMLElement>(".page-surface");
  // The page's own rows and columns, never less than a key and sharing the rest.
  expect(surface?.style.gridTemplateColumns).toBe("repeat(3, minmax(64px, 1fr))");
  expect(surface?.style.gridTemplateRows).toBe("repeat(2, minmax(64px, 1fr))");
  expect(surface?.dataset.mode).toBe("fill");
  // Not centred, and with no key size for the fixed icon.
  expect(surface?.style.justifyContent).toBe("");
  expect(surface?.style.alignContent).toBe("");
  expect(surface?.style.getPropertyValue("--rt-key-size")).toBe("");
  // The buttons keep their cells.
  expect(cellOf("d")).toEqual(["2 / span 1", "3 / span 1"]);
});

test("fill mode has no empty slots", () => {
  const { container } = showing(THREE_BY_TWO, 2, 3, FILL_GRID);
  // Two cells of the page and all the keys around it have no button.
  expect(container.querySelectorAll(".plinth-slot")).toHaveLength(0);
  expect(screen.getAllByRole("button")).toHaveLength(4);
});

/** The presses sent to the backend, with their arguments as sent. */
function presses() {
  return invokeMock.mock.calls.filter(([cmd]) => cmd === "press");
}

/** `Volume up` and `Volume down` side by side, as the first page of the panel. */
function twoButtons() {
  showing(inRow([component("volume_up", "Volume up"), component("volume_down", "Volume down")]), 1, 2);
  return {
    volumeUp: screen.getByRole("button", { name: "Volume up" }),
    volume_down: screen.getByRole("button", { name: "Volume down" }),
  };
}

/** Lays `button` out at 10–90 on both axes, as jsdom lays nothing out. */
function placed(button: HTMLElement): HTMLElement {
  vi.spyOn(button, "getBoundingClientRect").mockReturnValue({
    x: 10,
    y: 10,
    left: 10,
    top: 10,
    right: 90,
    bottom: 90,
    width: 80,
    height: 80,
    toJSON: () => ({}),
  });
  return button;
}

test("two fingers on two buttons press both", () => {
  const { volumeUp, volume_down } = twoButtons();
  placed(volumeUp);
  placed(volume_down);
  const finger = (pointerId: number) => ({ pointerId, pointerType: "touch", clientX: 50, clientY: 50 });
  fireEvent.pointerDown(volumeUp, finger(1));
  fireEvent.pointerDown(volume_down, finger(2));
  fireEvent.pointerUp(volumeUp, finger(1));
  fireEvent.pointerUp(volume_down, finger(2));
  expect(presses()).toStrictEqual([
    ["press", { componentId: "volume_up", viewKey: "root/p0", touch: true }],
    ["press", { componentId: "volume_down", viewKey: "root/p0", touch: true }],
  ]);
});

test("a swipe that starts on a button does not press it", () => {
  const { volumeUp } = twoButtons();
  fireEvent.pointerDown(volumeUp, { pointerId: 1, pointerType: "mouse" });
  // The page surface is being dragged when the pointer goes up.
  guards[0].dragStarted();
  fireEvent.pointerUp(volumeUp, { pointerId: 1, pointerType: "mouse" });
  expect(presses()).toEqual([]);
});

test("a key press presses with the keyboard", () => {
  const { volumeUp } = twoButtons();
  // Enter and Space click a button with no pointer: `detail` 0.
  fireEvent.click(volumeUp, { detail: 0 });
  expect(presses()).toStrictEqual([["press", { componentId: "volume_up", viewKey: "root/p0" }]]);
});

test("a touch press says it was a touch", () => {
  const { volumeUp } = twoButtons();
  placed(volumeUp);
  fireEvent.pointerDown(volumeUp, { pointerId: 1, pointerType: "touch", clientX: 20, clientY: 80 });
  // On the edge of the button: still inside.
  fireEvent.pointerUp(volumeUp, { pointerId: 1, pointerType: "touch", clientX: 90, clientY: 90 });
  expect(presses()).toStrictEqual([["press", { componentId: "volume_up", viewKey: "root/p0", touch: true }]]);
});

test("a touch released outside the button does not press", () => {
  const { volumeUp } = twoButtons();
  placed(volumeUp);
  fireEvent.pointerDown(volumeUp, { pointerId: 1, pointerType: "touch", clientX: 50, clientY: 50 });
  // A finger lifts on the button it went down on, wherever it is by then.
  fireEvent.pointerUp(volumeUp, { pointerId: 1, pointerType: "touch", clientX: 91, clientY: 50 });
  expect(presses()).toEqual([]);
});

test("a mouse click presses once", async () => {
  const { volumeUp } = twoButtons();
  await userEvent.click(volumeUp);
  expect(invokeMock).toHaveBeenCalledTimes(1);
  expect(presses()).toStrictEqual([["press", { componentId: "volume_up", viewKey: "root/p0" }]]);
});

test("a right button does not press", () => {
  const { volumeUp } = twoButtons();
  fireEvent.pointerDown(volumeUp, { pointerId: 1, pointerType: "mouse", button: 2 });
  fireEvent.pointerUp(volumeUp, { pointerId: 1, pointerType: "mouse", button: 2 });
  expect(presses()).toEqual([]);
});

/** A button with no tap that shows `label`, in the cell `at`, `enabled` as Rust sends it: never. */
function readout(id: string, label: string, at = { row: 0, col: 0 }): ComponentDto {
  return { ...component(id, label, at), actionKind: "none", enabled: false };
}

test("a button with no tap is an image of its label, not a button", () => {
  showing(inRow([readout("clock", "13:05"), component("volume_up", "Volume up")]), 1, 2);

  const clock = screen.getByRole("img", { name: "13:05" });
  expect(clock.tagName).not.toBe("BUTTON");
  expect(screen.queryByRole("button", { name: "13:05" })).toBeNull();
  // Never dimmed: there is nothing to make available.
  expect(clock.hasAttribute("aria-disabled")).toBe(false);
  expect(clock.textContent).toBe("13:05");
  expect(clock.style.gridColumn).toBe("1 / span 1");
  // Its neighbour is still a button.
  expect(screen.getByRole("button", { name: "Volume up" })).toBeTruthy();
});

test("a button with no tap never presses", () => {
  showing([readout("clock", "13:05")], 1, 1);
  const clock = screen.getByRole("img", { name: "13:05" });

  for (const pointerType of ["mouse", "touch"]) {
    fireEvent.pointerDown(clock, { pointerId: 1, pointerType, clientX: 50, clientY: 50 });
    fireEvent.pointerUp(clock, { pointerId: 1, pointerType, clientX: 50, clientY: 50 });
  }
  fireEvent.click(clock, { detail: 0 });
  fireEvent.click(clock, { detail: 1 });

  expect(presses()).toEqual([]);
});

test("on a page too, a Quit without a name is called so in the language of Plinth", () => {
  const quit = appComponent("bye", "", "quit");
  const inPage = [{ ...quit, label: null, hideLabel: true }, { ...quit, id: "end", label: " " }, { ...component("map"), label: null }];
  render(
    <TextsProvider language="es">
      <PageView
        page={{ components: inRow(inPage), rows: 1, cols: 3 }}
        viewKey="root/p0"
        generation={1}
        change="none"
        grid={MEDIUM_GRID}
        canSwipe
        transitionMs={200}
        motion="always"
        locked={false}
      mouseGuard
        language="en"
      />
    </TextsProvider>,
  );
  const words = screen.getAllByRole("button", { name: "Salir" });
  expect(words.map((word) => word.getAttribute("lang"))).toEqual([null, null]);
  // Any other is called by its id, in the language of the template.
  expect(screen.getByRole("button", { name: "map" }).getAttribute("lang")).toBe("en");
});
