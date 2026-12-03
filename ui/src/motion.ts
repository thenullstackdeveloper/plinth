import type { Effects, NavTransition, ViewKey } from "./adapters/panelApi";

/** Motion's transition for the change of page, from `motion.page-transition` in milliseconds. */
export function pageTransition(ms: number): { duration: number } {
  return { duration: ms / 1000 };
}

/**
 * The spring that brings the surface back to its place when a swipe does not
 * change page (an edge refused, a swipe too short). Close to critical damping
 * (2·√1000 ≈ 63), so it comes back fast without overshooting, and fixed: it
 * does not follow `motion.page-transition`, because it is not a change of page.
 */
export const snapBack = { bounceStiffness: 1000, bounceDamping: 63 };

/** A change of page of the template's `effects.page_transition` catalogue. */
export type PageTransitionKind = Effects["pageTransition"];

/** How a change of view moves: the side it comes from, and whether it moves at all. */
export type PageMotion = { dir: 1 | -1; animate: boolean };

/**
 * The motion of the change Rust reports. `push` and `replace` move like
 * `next`, and `pop` like `prev`, until the folders bring their own.
 */
export function pageMotion(transition: NavTransition): PageMotion {
  switch (transition) {
    case "none":
      return { dir: 1, animate: false };
    case "next":
    case "push":
    case "replace":
      return { dir: 1, animate: true };
    case "prev":
    case "pop":
      return { dir: -1, animate: true };
  }
}

/** The key a drawn page animates by: the same page of another template is another page. */
export function animationKey(generation: number, key: ViewKey): string {
  return `${generation}:${key}`;
}

/** One state of a page during its change: where it is, how opaque, and, for a still one, its own transition. */
type PageState = { transform: string; opacity: number; transition?: { duration: number } };

/** The page in its place, opaque, at once: its transition of 0 wins over the component's. */
const STILL: PageState = { transform: "translateX(0%)", opacity: 1, transition: { duration: 0 } };

/**
 * Motion's variants for the change of page of `kind`, for a `.page-slide`:
 * `enter` and `exit` take the change's `PageMotion`, its side (1 from the
 * next page, -1 from the one before) and whether it moves. A change that
 * does not move, and every change of `none`, is the still page. The duration
 * is the component's (`pageTransition`), except for the still states, whose
 * transition of 0 wins over it.
 */
export function pageVariantsFor(kind: PageTransitionKind): {
  enter: (motion: PageMotion) => PageState;
  center: PageState;
  exit: (motion: PageMotion) => PageState;
} {
  switch (kind) {
    case "slide":
      return {
        enter: ({ dir, animate }) => (animate ? { transform: `translateX(${dir * 100}%)`, opacity: 0 } : STILL),
        center: { transform: "translateX(0%)", opacity: 1 },
        exit: ({ dir, animate }) => (animate ? { transform: `translateX(${-dir * 100}%)`, opacity: 0 } : STILL),
      };
    case "fade":
      return {
        enter: ({ animate }) => (animate ? { transform: "translateX(0%)", opacity: 0 } : STILL),
        center: { transform: "translateX(0%)", opacity: 1 },
        exit: ({ animate }) => (animate ? { transform: "translateX(0%)", opacity: 0 } : STILL),
      };
    case "none":
      return { enter: () => STILL, center: STILL, exit: () => STILL };
  }
}
