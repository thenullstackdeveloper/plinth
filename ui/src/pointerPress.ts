/** When the pointers on one button press it. */
export type PointerPress = {
  /** A pointer went down on the button. */
  down(pointerId: number): void;
  /** A pointer went up, over the button or not: `true` when that is a press. */
  up(pointerId: number, inside: boolean): boolean;
  /** A pointer will never press: the browser took it, or a mouse left the button. */
  cancel(pointerId: number): void;
};

/**
 * One press per lift of the pointer that went down first on a button, if it
 * goes up inside, however long it was held. While that pointer is down, any
 * other one on the same button is ignored, so several fingers on one button
 * press it once. The caller says what `inside` is: a finger lifts on the
 * button it went down on even after moving off it, so for a finger only the
 * caller can tell.
 */
export function createPointerPress(): PointerPress {
  let owner: number | null = null;
  return {
    down(pointerId) {
      if (owner === null) owner = pointerId;
    },
    up(pointerId, inside) {
      if (owner !== pointerId) return false;
      owner = null;
      return inside;
    },
    cancel(pointerId) {
      if (owner === pointerId) owner = null;
    },
  };
}
