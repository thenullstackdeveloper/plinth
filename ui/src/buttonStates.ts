import type { EditButton, EditFace } from "./adapters/panelApi";
import { capital, stateName } from "./buttonAction";
import type { Say } from "./keyNames";

/** The states of `button` to choose among, by their names; `null` is the button itself. None, if it writes none. */
export function statesOf({ faces }: EditButton, say: Say): { face: number | null; name: string }[] {
  if (faces.length === 0) return [];
  const [on, off] = ["on", "off"].map((value) => {
    const at = faces.findIndex((face) => face.value === value);
    return at === -1 ? null : at;
  });
  const isOnOrOff = on !== null || off !== null;
  // The one of the two that it does not write is the button itself. With both, the button is what they share.
  const all = isOnOrOff
    ? [
        ...(on !== null && off !== null ? [{ face: null, name: say.stateBoth }] : []),
        { face: off, name: say.stateOff },
        { face: on, name: say.stateOn },
      ]
    : [{ face: null, name: say.stateNormal }, ...faces.map(({ value }, face) => ({ face, name: stateName(value, say) }))];
  return all.map(({ face, name }) => ({ face, name: capital(name) }));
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
