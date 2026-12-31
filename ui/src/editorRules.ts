import type { EditAction, EditButton, EditTemplate } from "./adapters/panelApi";
import { isPanelToggle, withTap } from "./buttonStates";

/**
 * What the gestures of a button take, as the template format has it (`docs/templates.md`): for the window to
 * offer only what loads, and to say why the rest does not.
 */

export type Gesture = "tap" | "longPress" | "doubleTap";

export const GESTURES: Gesture[] = ["tap", "longPress", "doubleTap"];

/** Why something cannot be done with a gesture; the texts say each one. */
export type Why =
  /** A long press or a double tap on a button without a tap. */
  | "tapFirst"
  /** A long press or a double tap on a button that quits, locks or keeps the mouse off. */
  | "onlyTap"
  /** Quitting, locking or keeping the mouse off in a long press or a double tap. */
  | "inTheTap"
  /** One of those three as the tap of a button with more gestures. */
  | "noGestures"
  /** An action of the panel as the tap of a button that shows something. */
  | "showsPanel"
  /** A key held or repeated by the tap of a button that shows something. */
  | "showsRuns"
  /** A key repeated while it is touched, on a button with more gestures. */
  | "repeatAlone"
  /** A key held or repeated while another gesture has one. */
  | "oneRuns"
  /** A macro on a loop that goes somewhere. */
  | "loopGoes"
  /** No tap. */
  | "needsTap"
  /** Anything but keys once or a macro in a state. */
  | "stateKeys"
  /** Something for a state of a button without a tap. */
  | "stateNoTap"
  /** A long press or a double tap in a state. */
  | "stateGesture"
  /** Something for a state of a button that locks or keeps the mouse off. */
  | "alwaysDoes";

const ONLY_TAP = ["app.quit", "app.toggle_lock", "app.toggle_mouse_guard"];

const isOnlyTap = (action: EditAction | null) => action?.kind === "app" && ONLY_TAP.includes(action.action);
const runs = (action: EditAction | null) =>
  action?.kind === "hold" || action?.kind === "loop" || action?.kind === "repeat";

/** Whether it only sends keys, once each: what a state can do. One the editor does not know is of the game. */
const onlySends = (action: EditAction) =>
  action.kind === "keys" || action.kind === "other" || (action.kind === "steps" && !action.steps.some(({ kind }) => kind === "app"));

/**
 * Whether `button` can do without a tap: it shows something, and none of its states sends anything of its own
 * or is of being on or off, which a tap changes.
 */
const onlyShows = ({ shows, faces }: EditButton) =>
  shows && faces.every(({ value, tap }) => tap === null && value !== "on" && value !== "off");

/** Whether all that is written of `button` is how it looks while it is on or off, which is all the lock and the mouse take. */
const onlyLooks = ({ faces }: EditButton) =>
  faces.length > 0 && faces.every(({ value, tap }) => tap === null && (value === "on" || value === "off"));

/**
 * Why `action` cannot be what `gesture` of `button` does, or of its state `face`; null when it can. No action takes
 * the gesture away; in a state, it is what the button does again. `before` is the button in the text the draft is
 * made of, whose states may come back with another tap (`withTap`).
 */
export function whyNot(
  button: EditButton,
  gesture: Gesture,
  action: EditAction | null,
  face: number | null = null,
  before?: EditButton,
): Why | null {
  const turns = isPanelToggle(button.tap);
  if (face !== null) {
    if (gesture !== "tap") return "stateGesture";
    if (action === null) return null;
    if (turns) return "alwaysDoes";
    if (button.tap === null) return "stateNoTap";
    return onlySends(action) ? null : "stateKeys";
  }
  const isTap = gesture === "tap";
  const others = GESTURES.filter((one) => one !== gesture).map((one) => button[one]);
  const hasOthers = others.some((other) => other !== null);
  if (action === null) return isTap && (turns || !onlyShows(button) || hasOthers) ? "needsTap" : null;
  if (!isTap && button.tap === null) return "tapFirst";
  if (!isTap && isOnlyTap(button.tap)) return "onlyTap";
  if (!isTap && isOnlyTap(action)) return "inTheTap";
  if (isTap && isOnlyTap(action) && hasOthers) return "noGestures";
  const after = isTap ? withTap(button, action, before) : null;
  // One that was the lock or the mouse guard in the text has there only what both take.
  const isStillSeen = isPanelToggle(action) && (turns || isPanelToggle(before?.tap ?? null) || (after !== null && onlyLooks(after)));
  if (after?.shows && action.kind === "app" && !isStillSeen) return "showsPanel";
  if (after?.shows && runs(action)) return "showsRuns";
  if (action.kind === "repeat" ? !isTap || hasOthers : !isTap && button.tap?.kind === "repeat") return "repeatAlone";
  if (runs(action) && others.some(runs)) return "oneRuns";
  if (action.kind === "loop" && action.steps.some((step) => step.kind === "app")) return "loopGoes";
  return null;
}

/** The page or the folder `action` goes to and `template` does not have, by its id; null when it has them all. */
export function missingTarget(action: EditAction, template: EditTemplate): string | null {
  const steps = action.kind === "steps" || action.kind === "loop" ? action.steps : [action];
  for (const step of steps) {
    if (step.kind !== "app") continue;
    const [name, id = ""] = step.action.split(":");
    const isHere =
      name === "app.go_to_page"
        ? template.pages.some(({ place }) => place.kind === "page" && place.folder === null && place.page === id)
        : name !== "app.open_folder" || template.folders.some((folder) => folder.id === id);
    if (!isHere) return id;
  }
  return null;
}
