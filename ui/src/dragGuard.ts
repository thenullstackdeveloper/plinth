export type DragGuard = {
  dragStarted(): void;
  dragEnded(): void;
  shouldIgnorePress(): boolean;
};

/**
 * Discards the press of the pointer that ends a drag, so a swipe that starts
 * on a button does not press it. The mark is cleared on the next tick, after
 * that pointer's lift has been dispatched.
 */
export function createDragGuard(schedule: (fn: () => void) => void = (fn) => setTimeout(fn, 0)): DragGuard {
  let dragging = false;
  return {
    dragStarted() {
      dragging = true;
    },
    dragEnded() {
      schedule(() => {
        dragging = false;
      });
    },
    shouldIgnorePress: () => dragging,
  };
}
