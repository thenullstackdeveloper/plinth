import type { EditAction, EditButton, EditTemplate } from "./adapters/panelApi";
import { isPanelToggle, withTap } from "./buttonStates";
import { placeCalled } from "./store/editorStore";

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
  // One with a widget needs no tap, and takes any: its template says which gesture does something.
  const hasWidget = button.widget != null;
  if (action === null) return isTap && !hasWidget && (turns || !onlyShows(button) || hasOthers) ? "needsTap" : null;
  if (!isTap && !hasWidget && button.tap === null) return "tapFirst";
  if (!isTap && isOnlyTap(button.tap)) return "onlyTap";
  if (!isTap && isOnlyTap(action)) return "inTheTap";
  if (isTap && isOnlyTap(action) && hasOthers) return "noGestures";
  const after = isTap ? withTap(button, action, before) : null;
  // One that was the lock or the mouse guard in the text has there only what both take.
  const isStillSeen = isPanelToggle(action) && (turns || isPanelToggle(before?.tap ?? null) || (after !== null && onlyLooks(after)));
  const showsText = after?.shows === true && !hasWidget;
  if (showsText && action.kind === "app" && !isStillSeen) return "showsPanel";
  if (showsText && runs(action)) return "showsRuns";
  if (action.kind === "repeat" ? !isTap || hasOthers : !isTap && button.tap?.kind === "repeat") return "repeatAlone";
  if (runs(action) && others.some(runs)) return "oneRuns";
  if (action.kind === "loop" && action.steps.some((step) => step.kind === "app")) return "loopGoes";
  return null;
}

/** Where the panel goes with `action`, or in one of its steps: to a page of the root or into a folder. */
const placesGone = (action: EditAction): string[] => {
  const steps = action.kind === "steps" || action.kind === "loop" ? action.steps : [action];
  const apps = steps.flatMap((step) => (step.kind === "app" ? [step.action] : []));
  return apps.filter((one) => one.startsWith("app.go_to_page:") || one.startsWith("app.open_folder:"));
};

/** The page or the folder `action` goes to and `template` does not have, by its id; null when it has them all. */
export function missingTarget(action: EditAction, template: EditTemplate): string | null {
  const missing = placesGone(action).find((one) => placeCalled(one, template) === undefined);
  return missing === undefined ? null : missing.slice(missing.indexOf(":") + 1);
}

/**
 * What the first page or folder that `action` goes to is, if `template` has another one in its place: it is called in another
 * way there than in the template it comes from (`called`, by the action that goes there). Every template numbers its own
 * from one, so the same id says nothing; and of two without a name nobody knows that they are the same.
 */
export function anotherTarget(action: EditAction, template: EditTemplate, called: Record<string, string | null>): "page" | "folder" | null {
  const other = placesGone(action).find((one) => {
    const here = placeCalled(one, template);
    return here === null || here !== called[one];
  });
  if (other === undefined) return null;
  return other.startsWith("app.go_to_page:") ? "page" : "folder";
}
