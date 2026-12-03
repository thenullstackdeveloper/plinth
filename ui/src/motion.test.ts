import { expect, test } from "vitest";

import type { NavTransition } from "./adapters/panelApi";
import { animationKey, type PageMotion, pageMotion, pageTransition, pageVariantsFor } from "./motion";

test("pageTransition turns the token's milliseconds into Motion's seconds", () => {
  expect(pageTransition(200)).toEqual({ duration: 0.2 });
});

test("pageTransition of 0ms changes page at once", () => {
  expect(pageTransition(0)).toEqual({ duration: 0 });
});

test("pageMotion maps every backend transition", () => {
  const transitions: NavTransition[] = ["none", "next", "prev", "push", "pop", "replace"];
  expect(Object.fromEntries(transitions.map((t) => [t, pageMotion(t)]))).toEqual({
    none: { dir: 1, animate: false },
    next: { dir: 1, animate: true },
    prev: { dir: -1, animate: true },
    push: { dir: 1, animate: true },
    pop: { dir: -1, animate: true },
    replace: { dir: 1, animate: true },
  });
});

test("animationKey is the generation and the view's key", () => {
  expect(animationKey(2, "root/p1")).toBe("2:root/p1");
});

test("pageVariantsFor gives no movement for fade, no duration for none, and the still page without animate", () => {
  const moves: PageMotion[] = [
    { dir: 1, animate: true },
    { dir: -1, animate: true },
  ];
  // `slide` moves the pages across, from the side the change comes from.
  const slide = pageVariantsFor("slide");
  expect(moves.map((m) => [slide.enter(m).transform, slide.exit(m).transform])).toEqual([
    ["translateX(100%)", "translateX(-100%)"],
    ["translateX(-100%)", "translateX(100%)"],
  ]);
  // `fade` only fades: every state is at the page's place, whatever the direction.
  const fade = pageVariantsFor("fade");
  for (const m of moves) {
    expect(fade.enter(m)).toEqual({ transform: "translateX(0%)", opacity: 0 });
    expect(fade.exit(m)).toEqual({ transform: "translateX(0%)", opacity: 0 });
  }
  expect(fade.center).toEqual({ transform: "translateX(0%)", opacity: 1 });
  // `none` is the new page at once: in place, opaque, and with no duration,
  // which a variant's own transition gives over the component's.
  const none = pageVariantsFor("none");
  const still = { transform: "translateX(0%)", opacity: 1, transition: { duration: 0 } };
  for (const m of moves) {
    expect(none.enter(m)).toEqual(still);
    expect(none.exit(m)).toEqual(still);
  }
  expect(none.center).toEqual(still);
  // A change that does not move is the still page with `slide` and `fade` too, from either side.
  for (const kind of ["slide", "fade"] as const) {
    const variants = pageVariantsFor(kind);
    for (const dir of [1, -1] as const) {
      expect(variants.enter({ dir, animate: false }), kind).toEqual(still);
      expect(variants.exit({ dir, animate: false }), kind).toEqual(still);
    }
  }
});
