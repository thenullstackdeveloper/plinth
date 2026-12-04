/** The fingers on the panel, as they go down and up. */
export type TouchEnd = {
  /** A finger touched the panel. */
  down(pointerId: number): void;
  /** A finger left the panel, lifted or taken by the browser. */
  up(pointerId: number): void;
};

/**
 * Calls `send` once, `delayMs` after the last finger leaves the panel. A
 * finger that touches it again before then cancels that call; the next lift
 * schedules a new one. The caller passes only the pointers of a finger.
 */
export function createTouchEnd(send: () => void, delayMs = 100): TouchEnd {
  const fingers = new Set<number>();
  let pending: ReturnType<typeof setTimeout> | undefined;
  return {
    down(pointerId) {
      fingers.add(pointerId);
      if (pending !== undefined) {
        clearTimeout(pending);
        pending = undefined;
      }
    },
    up(pointerId) {
      if (!fingers.delete(pointerId) || fingers.size > 0) return;
      pending = setTimeout(() => {
        pending = undefined;
        send();
      }, delayMs);
    },
  };
}
