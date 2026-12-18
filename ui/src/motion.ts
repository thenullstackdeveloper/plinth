import type { Effects, MotionMode, NavTransition, ViewKey } from "./adapters/panelApi";

/** Motion's transition for the change of page, from `motion.page-transition.duration` in milliseconds. */
export function pageTransition(ms: number): { duration: number } {
  return { duration: ms / 1000 };
}

/**
 * The spring that brings the surface back to its place when a swipe does not
 * change page (an edge refused, a swipe too short). Close to critical damping
 * (2·√1000 ≈ 63), so it comes back fast without overshooting, and fixed: it
 * does not follow `motion.page-transition.duration`, because it is not a change of page.
 */
export const snapBack = { bounceStiffness: 1000, bounceDamping: 63 };

/** A change of page of the template's `effects.page_transition` catalogue. */
export type PageTransitionKind = Effects["pageTransition"];

/**
 * How a change of view moves: `slide` across, `zoom` in place, `fade` in
 * place, or `none`, at once; and its side, 1 from the next page or into a
 * folder, -1 from the page before or out of a folder.
 */
export type ViewChange = { move: "slide" | "zoom" | "fade" | "none"; dir: 1 | -1 };

/**
 * The move of the change Rust reports, under the template's `kind` and the
 * system's "reduce motion" (`reduced`). With `slide`, a change of page
 * slides and a change of folder (`push`, `pop`, `replace`) zooms; `fade`
 * fades both and `none` changes at once. Reduced, whatever would slide or
 * zoom fades instead. The side follows the transition alone: 1 for `next`,
 * `push` and `none`; -1 for `prev`, `pop` and `replace`.
 */
export function viewChange(transition: NavTransition, kind: PageTransitionKind, reduced: boolean): ViewChange {
  const dir = transition === "prev" || transition === "pop" || transition === "replace" ? -1 : 1;
  if (transition === "none" || kind === "none") return { move: "none", dir };
  if (kind === "fade" || reduced) return { move: "fade", dir };
  return { move: transition === "next" || transition === "prev" ? "slide" : "zoom", dir };
}

/**
 * Whether the panel moves as with "reduce motion", under the user's `motion`
 * and the system's own "reduce motion" (`systemReduced`): never with
 * `always`, always with `reduced`, and as the system says with `system`.
 */
export function isReduced(motion: MotionMode, systemReduced: boolean): boolean {
  if (motion === "always") return false;
  if (motion === "reduced") return true;
  return systemReduced;
}

/** The key a drawn page animates by: the same page of another template is another page. */
export function animationKey(generation: number, key: ViewKey): string {
  return `${generation}:${key}`;
}

/**
 * One state of a page during its change: where it is and at what size, how
 * opaque, its layer, and, for a still one, its own transition. `zIndex` is
 * not animated: Motion sets it as the change starts, or, as `transitionEnd`,
 * as it ends.
 */
type PageState = {
  transform: string;
  opacity: number;
  zIndex?: number;
  transitionEnd?: { zIndex: number };
  transition?: { duration: number };
};

/** How small a folder's page is when it starts zooming in, or ends zooming out. */
const ZOOM_SCALE = 0.92;

/**
 * The `transform` of a page `x` percent of its width across, at `scale`:
 * always of this one form, so Motion can blend any two states.
 */
function placed(x: number, scale: number): string {
  return `translateX(${x}%) scale(${scale})`;
}

/** The page in its place, opaque, at once: its transition of 0 wins over the component's. */
const STILL: PageState = { transform: placed(0, 1), opacity: 1, zIndex: 0, transition: { duration: 0 } };

/**
 * Motion's variants for a `.page-slide`. `enter` and `exit` take the
 * change's `ViewChange`, which `AnimatePresence` gives the leaving page too.
 * `slide` comes from the side of `dir`; `fade` stays in place. A zoom into a
 * folder grows the new page from 0.92 over the one it covers, which stays
 * at its size; a zoom out of it shrinks the leaving page to 0.92 over the
 * one it uncovers. The page that zooms is on the upper layer for the whole
 * change, and every page goes back to the lower one when its change ends.
 * `none` is the still page. The duration is the component's
 * (`pageTransition`), except for the still states, whose transition of 0
 * wins over it.
 */
export function variantsFor(): {
  enter: (change: ViewChange) => PageState;
  center: PageState;
  exit: (change: ViewChange) => PageState;
} {
  return {
    enter: ({ move, dir }) => {
      switch (move) {
        case "slide":
          return { transform: placed(dir * 100, 1), opacity: 0, zIndex: 0 };
        case "zoom":
          return dir === 1
            ? { transform: placed(0, ZOOM_SCALE), opacity: 0, zIndex: 1 }
            : { transform: placed(0, 1), opacity: 0, zIndex: 0 };
        case "fade":
          return { transform: placed(0, 1), opacity: 0, zIndex: 0 };
        case "none":
          return STILL;
      }
    },
    center: { transform: placed(0, 1), opacity: 1, transitionEnd: { zIndex: 0 } },
    exit: ({ move, dir }) => {
      switch (move) {
        case "slide":
          return { transform: placed(-dir * 100, 1), opacity: 0, zIndex: 0 };
        case "zoom":
          return dir === 1
            ? { transform: placed(0, 1), opacity: 0, zIndex: 0 }
            : { transform: placed(0, ZOOM_SCALE), opacity: 0, zIndex: 1 };
        case "fade":
          return { transform: placed(0, 1), opacity: 0, zIndex: 0 };
        case "none":
          return STILL;
      }
    },
  };
}
