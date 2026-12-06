import { expect, test } from "vitest";

import type { MotionMode, NavTransition } from "./adapters/panelApi";
import {
  animationKey,
  isReduced,
  type PageTransitionKind,
  pageTransition,
  type ViewChange,
  variantsFor,
  viewChange,
} from "./motion";

test("pageTransition turns the token's milliseconds into Motion's seconds", () => {
  expect(pageTransition(200)).toEqual({ duration: 0.2 });
});

test("isReduced follows the user's choice, and the system only with system", () => {
  // [motion, the system's "reduce motion", reduced].
  const table: [MotionMode, boolean, boolean][] = [
    ["system", false, false],
    ["system", true, true],
    ["always", false, false],
    ["always", true, false],
    ["reduced", false, true],
    ["reduced", true, true],
  ];
  for (const [motion, systemReduced, reduced] of table) {
    expect(isReduced(motion, systemReduced), `${motion}, system ${systemReduced}`).toBe(reduced);
  }
});

test("pageTransition of 0ms changes page at once", () => {
  expect(pageTransition(0)).toEqual({ duration: 0 });
});

test("viewChange gives every transition its move", () => {
  // Every backend transition, under every effect, with and without the
  // system's "reduce motion": [transition, effect, reduced, move, dir].
  const table: [NavTransition, PageTransitionKind, boolean, ViewChange["move"], 1 | -1][] = [
    ["none", "slide", false, "none", 1],
    ["none", "slide", true, "none", 1],
    ["none", "fade", false, "none", 1],
    ["none", "fade", true, "none", 1],
    ["none", "none", false, "none", 1],
    ["none", "none", true, "none", 1],
    ["next", "slide", false, "slide", 1],
    ["next", "slide", true, "fade", 1],
    ["next", "fade", false, "fade", 1],
    ["next", "fade", true, "fade", 1],
    ["next", "none", false, "none", 1],
    ["next", "none", true, "none", 1],
    ["prev", "slide", false, "slide", -1],
    ["prev", "slide", true, "fade", -1],
    ["prev", "fade", false, "fade", -1],
    ["prev", "fade", true, "fade", -1],
    ["prev", "none", false, "none", -1],
    ["prev", "none", true, "none", -1],
    ["push", "slide", false, "zoom", 1],
    ["push", "slide", true, "fade", 1],
    ["push", "fade", false, "fade", 1],
    ["push", "fade", true, "fade", 1],
    ["push", "none", false, "none", 1],
    ["push", "none", true, "none", 1],
    ["pop", "slide", false, "zoom", -1],
    ["pop", "slide", true, "fade", -1],
    ["pop", "fade", false, "fade", -1],
    ["pop", "fade", true, "fade", -1],
    ["pop", "none", false, "none", -1],
    ["pop", "none", true, "none", -1],
    ["replace", "slide", false, "zoom", -1],
    ["replace", "slide", true, "fade", -1],
    ["replace", "fade", false, "fade", -1],
    ["replace", "fade", true, "fade", -1],
    ["replace", "none", false, "none", -1],
    ["replace", "none", true, "none", -1],
  ];
  expect(table).toHaveLength(6 * 3 * 2);
  const got = table.map(([t, kind, reduced]) => [t, kind, reduced, viewChange(t, kind, reduced)]);
  const want = table.map(([t, kind, reduced, move, dir]) => [t, kind, reduced, { move, dir }]);
  expect(got).toEqual(want);
});

test("animationKey is the generation and the view's key", () => {
  expect(animationKey(2, "root/p1")).toBe("2:root/p1");
});

const MOVES: ViewChange["move"][] = ["slide", "zoom", "fade", "none"];
const DIRS: ViewChange["dir"][] = [1, -1];

test("variantsFor gives the zoom its states", () => {
  const v = variantsFor();
  // Into a folder: the new page grows from 0.92 on top; the one it covers
  // stays at its size, below, and fades.
  expect(v.enter({ move: "zoom", dir: 1 })).toEqual({ transform: "translateX(0%) scale(0.92)", opacity: 0, zIndex: 1 });
  expect(v.exit({ move: "zoom", dir: 1 })).toEqual({ transform: "translateX(0%) scale(1)", opacity: 0, zIndex: 0 });
  // Out of it: the leaving page shrinks to 0.92 and fades on top; the one
  // under it comes back at its size.
  expect(v.exit({ move: "zoom", dir: -1 })).toEqual({ transform: "translateX(0%) scale(0.92)", opacity: 0, zIndex: 1 });
  expect(v.enter({ move: "zoom", dir: -1 })).toEqual({ transform: "translateX(0%) scale(1)", opacity: 0, zIndex: 0 });
  // At rest, every page is in its place, opaque, and back on the bottom layer
  // once its change has ended: never while it runs, so the page that zooms
  // in stays on top.
  expect(v.center).toEqual({ transform: "translateX(0%) scale(1)", opacity: 1, transitionEnd: { zIndex: 0 } });
  // Every state has the same transform, so Motion can blend any two of them.
  const shape = /^translateX\(-?\d+(\.\d+)?%\) scale\(\d+(\.\d+)?\)$/;
  const states = [v.center, ...MOVES.flatMap((move) => DIRS.flatMap((dir) => [v.enter({ move, dir }), v.exit({ move, dir })]))];
  for (const state of states) expect(state.transform).toMatch(shape);
  // …and a layer, at once or when the change ends.
  for (const state of states) expect(state.zIndex ?? state.transitionEnd?.zIndex).toBeTypeOf("number");
});

test("variantsFor slides, fades and changes at once", () => {
  const v = variantsFor();
  // `slide` moves the pages across, from the side the change comes from.
  expect(DIRS.map((dir) => [v.enter({ move: "slide", dir }).transform, v.exit({ move: "slide", dir }).transform])).toEqual([
    ["translateX(100%) scale(1)", "translateX(-100%) scale(1)"],
    ["translateX(-100%) scale(1)", "translateX(100%) scale(1)"],
  ]);
  // `fade` only fades: every state is at the page's place, whatever the direction.
  for (const dir of DIRS) {
    expect(v.enter({ move: "fade", dir })).toEqual({ transform: "translateX(0%) scale(1)", opacity: 0, zIndex: 0 });
    expect(v.exit({ move: "fade", dir })).toEqual({ transform: "translateX(0%) scale(1)", opacity: 0, zIndex: 0 });
  }
  // `none` is the new page at once: in place, opaque, and with no duration,
  // which a variant's own transition gives over the component's.
  const still = { transform: "translateX(0%) scale(1)", opacity: 1, zIndex: 0, transition: { duration: 0 } };
  for (const dir of DIRS) {
    expect(v.enter({ move: "none", dir })).toEqual(still);
    expect(v.exit({ move: "none", dir })).toEqual(still);
  }
});
