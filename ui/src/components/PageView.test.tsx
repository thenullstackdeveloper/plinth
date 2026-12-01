import { render, screen } from "@testing-library/react";
import { beforeEach, expect, test, vi } from "vitest";

import type { ComponentDto, KeyGrid } from "../adapters/panelApi";
import { usePanelStore } from "../store/panelStore";
import { component, inRow, spanning } from "../testing/views";
import { PageView } from "./PageView";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));

beforeEach(() => {
  usePanelStore.setState(usePanelStore.getInitialState(), true);
});

/** The keys the backend says fit the page area: `Medium` keys in the 900×300 window, with `Fixed keys`. */
const MEDIUM_GRID: KeyGrid = { cols: 8, rows: 3, keySize: 80, mode: "fixed" };

function showing(components: ComponentDto[], rows: number, cols: number, grid = MEDIUM_GRID) {
  return render(
    <PageView
      components={components}
      rows={rows}
      cols={cols}
      grid={grid}
      pageIndex={0}
      direction={null}
      locked={false}
      transitionMs={200}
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
  expect(surface?.style.getPropertyValue("--plinth-key-size")).toBe("80px");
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
  expect(surface?.style.getPropertyValue("--plinth-key-size")).toBe("");
  // The buttons keep their cells.
  expect(cellOf("d")).toEqual(["2 / span 1", "3 / span 1"]);
});

test("fill mode has no empty slots", () => {
  const { container } = showing(THREE_BY_TWO, 2, 3, FILL_GRID);
  // Two cells of the page and all the keys around it have no button.
  expect(container.querySelectorAll(".plinth-slot")).toHaveLength(0);
  expect(screen.getAllByRole("button")).toHaveLength(4);
});
