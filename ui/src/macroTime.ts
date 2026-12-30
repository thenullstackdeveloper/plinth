import type { EditStep } from "./adapters/panelApi";
import { chordKeys } from "./keyNames";

/** The most a macro can have, and the most a step of it can wait or hold its key. */
export const MOST = { steps: 16, ms: 3000 };

/** Between two keys in a row. */
const GAP = 30;
/** What a modifier is down before its key, what the key of a chord is when it is tapped, and what the modifier is after it. */
const SETTLE = 40;

function chordMs(chord: string, holdMs: number): number {
  if (chordKeys(chord).length < 2) return holdMs;
  return SETTLE + (holdMs === 0 ? SETTLE : holdMs) + SETTLE;
}

/**
 * How long `steps` take at least, as Rust counts it (`Sequence::min_duration`): a wait takes the place of the gap
 * between two keys, and going somewhere takes no time.
 */
export function macroMs(steps: EditStep[]): number {
  let ms = 0;
  let isAfterKeys = false;
  for (const step of steps) {
    if (step.kind === "wait") {
      ms += step.ms;
      isAfterKeys = false;
    } else if (step.kind !== "app") {
      // One this does not know is sent as a key is.
      const chords = step.kind === "keys" ? step.keys.map((chord) => chordMs(chord, step.holdMs ?? 0)) : [0];
      if (isAfterKeys) ms += GAP;
      ms += chords.reduce((all, one) => all + one, 0) + GAP * (chords.length - 1);
      isAfterKeys = true;
    }
  }
  return ms;
}
