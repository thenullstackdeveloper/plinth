import type { NavIntent } from "./adapters/panelApi";

/** Fraction of the page width a drag must cover to change page. */
const DISTANCE_THRESHOLD = 0.25;
/** Flick speed, in px/s, that changes page even on a short drag. */
const VELOCITY_THRESHOLD = 500;

/** The way a swipe goes: to the next page or to the one before. */
export type SwipeDirection = "next" | "prev";

/**
 * Decides the page change at the end of a drag. The distance wins over the
 * velocity; dragging left goes to the next page. Without a measured width only
 * the velocity counts.
 */
export function swipeDirection(offsetX: number, velocityX: number, width: number): SwipeDirection | null {
  if (width > 0) {
    if (offsetX <= -width * DISTANCE_THRESHOLD) return "next";
    if (offsetX >= width * DISTANCE_THRESHOLD) return "prev";
  }
  if (velocityX <= -VELOCITY_THRESHOLD) return "next";
  if (velocityX >= VELOCITY_THRESHOLD) return "prev";
  return null;
}

/**
 * The `onDragEnd` logic of the page, free of Motion so it can be tested: a
 * swipe asks Rust for the next page or the one before. Does nothing unless
 * `allowed`, Rust's `canSwipe`: the drag is already held back, and Rust would
 * refuse it anyway.
 */
export function handleSwipeEnd(
  info: { offset: { x: number }; velocity: { x: number } },
  width: number,
  allowed: boolean,
  navigate: (intent: NavIntent) => void,
): void {
  if (!allowed) return;
  const direction = swipeDirection(info.offset.x, info.velocity.x, width);
  if (direction !== null) navigate({ kind: direction === "next" ? "nextPage" : "prevPage" });
}
