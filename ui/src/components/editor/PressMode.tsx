import type { EditAction, EditButton } from "../../adapters/panelApi";
import { EVERY, everyOf, modeOf, type PressMode as Mode } from "../../buttonAction";
import { type Gesture, whyNot } from "../../editorRules";
import { useSay } from "../../keyNames";
import { Choices } from "./Choices";
import { NumberField } from "./Fields";

export interface PressModeProps {
  button: EditButton;
  gesture: Gesture;
  /** The state of the button it is of, or null for the button itself. */
  face?: number | null;
  /** What the gesture does now. */
  action: EditAction;
  modes: Mode[];
  /** What it does now, pressed in another way. */
  as: (mode: Mode, everyMs: number) => EditAction;
  /** Every how long it goes at first. */
  first: number;
  disabled?: boolean;
  /** `join` says that it goes on with the change before, to undo both at once. */
  onChange: (action: EditAction, join?: string) => void;
}

/** How a key or a macro is pressed: once, while it is touched, until another tap or on a loop, and every how long. */
export function PressMode({ button, gesture, face = null, action, modes, as, first, disabled, onChange }: PressModeProps) {
  const say = useSay();
  const mode = modeOf(action);
  const every = everyOf(action) ?? first;
  const names: Record<Mode, string> = {
    once: say.once,
    repeat: say.whileTouched,
    hold: say.untilTap,
    loop: say.onALoop,
  };
  const meanings: Record<Mode, string> = {
    once: say.onceIs,
    repeat: say.whileTouchedIs,
    hold: say.untilTapIs,
    loop: say.onALoopIs,
  };
  return (
    <Choices
      name={say.howPressed}
      options={modes.map((value) => {
        const why = whyNot(button, gesture, as(value, every), face);
        return { value, name: names[value], why: why && say[why] };
      })}
      chosen={mode}
      meaning={meanings[mode]}
      // All of a state has one reason, which is under the kinds of action.
      areReasonsSaid={face !== null}
      disabled={disabled}
      onChoose={(value) => onChange(as(value, every))}
    >
      {(mode === "repeat" || mode === "loop") && (
        <NumberField
          key={mode}
          name={say.every}
          value={every}
          least={EVERY.least}
          most={EVERY.most}
          disabled={disabled}
          onNumber={(ms) => onChange(as(mode, ms), `every:${button.id}:${gesture}`)}
        />
      )}
    </Choices>
  );
}
