import type { EditButton, EditFace } from "./adapters/panelApi";
import { capital, stateName } from "./buttonAction";
import type { Say } from "./keyNames";

/** The states of `button` to choose among, by their names; `null` is the button itself. None, if it writes none. */
export function statesOf({ faces }: EditButton, say: Say): { face: number | null; name: string }[] {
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

/** `button` with `shown` in its state `face`, or in itself for `null`. */
export function changedFace(button: EditButton, face: number | null, shown: Partial<EditFace>): EditButton {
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
