import type { EditAction, EditButton, EditFace } from "./adapters/panelApi";
import { capital, stateName } from "./buttonAction";
import type { Say } from "./keyNames";
import { NO_LOOK } from "./look";

/** The states of `button` to choose among, by their names; `null` is the button itself. None, if it writes none. */
export function statesOf(button: EditButton, say: Say): { face: number | null; name: string }[] {
  // What one with a widget shows is the widget, also when it is the lock.
  if (button.widget != null) return [];
  // The lock and the mouse guard have both, though they write neither.
  const faces = isPanelToggle(button.tap) && button.faces.length === 0 ? [faceOf(button, 0)] : button.faces;
  if (faces.length === 0) return [];
  const written = faces.map(({ value }, face) => ({ face, name: capital(stateName(value, say)), value }));
  const [on, off] = ["on", "off"].map((value) => written.filter((one) => one.value === value));
  const ofButton = (name: string) => [{ face: null, name: capital(name) }];
  // The one of the two that it does not write is the button itself. With both, the button is what they share.
  const all: { face: number | null; name: string }[] =
    on.length === 0 && off.length === 0
      ? [...ofButton(say.stateNormal), ...written]
      : [
          ...(on.length > 0 && off.length > 0 ? ofButton(say.stateBoth) : []),
          ...(off.length > 0 ? off : ofButton(say.stateOff)),
          ...(on.length > 0 ? on : ofButton(say.stateOn)),
        ];
  // One written again never comes on the panel, and is in the file all the same: it is told apart by its number.
  const times = new Map<string, number>();
  return all.map(({ face, name }) => {
    const time = (times.get(name) ?? 0) + 1;
    times.set(name, time);
    return { face, name: time === 1 ? name : `${name} (${time})` };
  });
}

/** What the state `face` of `button` is called: null for the button itself. */
export const stateCalled = (button: EditButton, face: number | null, say: Say): string | null =>
  face === null ? null : (statesOf(button, say).find((one) => one.face === face)?.name ?? null);

/** `button` as it is seen in its state `face`: what the state does not have is the button's. */
export function shownFace(button: EditButton, face: number | null): EditButton {
  const over = face === null ? undefined : button.faces[face];
  if (over === undefined) return button;
  const { look } = button;
  return {
    ...button,
    ...(over.label !== null && { label: over.label, labelLanguage: over.labelLanguage }),
    tap: over.tap ?? button.tap,
    look: {
      icon: over.look.icon ?? look.icon,
      image: over.look.image ?? look.image,
      // A state always has this one of the button.
      hideLabel: look.hideLabel,
      tone: over.look.tone ?? look.tone,
      style: { ...look.style, ...over.look.style },
      sublabel: over.look.sublabel ?? look.sublabel,
    },
  };
}

/** Whether a state has something that is not of the button. */
export const hasOwn = ({ label, tap, look }: EditFace): boolean =>
  label !== null || tap !== null || look.icon !== null || look.image !== null || look.tone !== null || look.sublabel !== null || Object.keys(look.style).length > 0;

/**
 * `button` with `shown` in its state `face`, or in itself for `null`. How the lock or the mouse guard is while it is
 * on is there once it has something, and goes with the last thing, but for one that `before`, the button in the text
 * the draft is made of, has empty or with a name only in languages that are not seen here: that one was written by hand.
 */
export function changedFace(button: EditButton, face: number | null, shown: Partial<EditFace>, before?: EditButton): EditButton {
  if (face !== null && isPanelToggle(button.tap)) {
    const all = button.faces.length === 0 ? [faceOf(button, face)] : button.faces;
    const faces = all.map((one, at) => (at === face ? { ...one, ...shown } : one));
    const isLeft = faces.length > 1 || faces[0].value !== "on" || hasOwn(faces[0]);
    const written = before?.faces.at(0);
    const isByHand =
      written !== undefined &&
      (!isPanelToggle(before?.tap ?? null) || !hasOwn(written) || (written.label === null && written.labelLanguage !== null));
    if (isLeft || isByHand) return { ...button, shows: true, faces };
    return { ...button, shows: before !== undefined && before.shows && before.faces.length === 0, faces: [] };
  }
  if (face !== null) return { ...button, faces: button.faces.map((one, at) => (at === face ? { ...one, ...shown } : one)) };
  const { label, labelLanguage, tap, look } = shown;
  return {
    ...button,
    // It has no other name to go back to.
    ...(label != null && { label }),
    ...(labelLanguage !== undefined && { labelLanguage }),
    ...(tap !== undefined && { tap }),
    ...(look !== undefined && { look }),
  };
}

/** Whether it turns the lock or the mouse guard: what is on or off is of the panel, and not of the button. */
export const isPanelToggle = (action: EditAction | null): boolean =>
  action?.kind === "app" && (action.action === "app.toggle_lock" || action.action === "app.toggle_mouse_guard");

/** Whether it writes nothing of how it is while it is on: then it has the colours the template gives to what is on. */
export const isOnOfTemplate = ({ tap, faces, shows }: EditButton): boolean => isPanelToggle(tap) && faces.length === 0 && !shows;

/** The state `face` of `button`, or one of `on` with nothing of its own while it writes none. */
export function faceOf(button: EditButton, face: number): EditFace {
  return button.faces[face] ?? { value: "on", label: null, labelLanguage: null, tap: null, look: NO_LOOK };
}

/**
 * `button` with `action` as its tap: with it goes how it is while it is on, if it no longer turns anything. What
 * `before`, the button in the text the draft is made of, shows cannot be taken away nor made again from here: one that
 * counted its taps there has its states back, and so does one that was the lock or the mouse guard and is it again.
 */
export function withTap(button: EditButton, action: EditAction | null, before?: EditButton): EditButton {
  const next = { ...button, tap: action };
  // One with a widget has no states, and shows it with any tap.
  if (button.widget != null) return next;
  const [was, is] = [isPanelToggle(button.tap), isPanelToggle(action)];
  if (was === is) return next;
  if (before !== undefined && isPanelToggle(before.tap) === is) return { ...next, shows: before.shows, faces: before.faces };
  return is ? next : { ...next, shows: false, faces: [] };
}
