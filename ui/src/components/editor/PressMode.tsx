import { useId, useState } from "react";

import { onlyKey } from "../../actionSummary";
import type { EditAction, EditButton } from "../../adapters/panelApi";
import { EVERY, everyOf, modeOf, pressed, type PressMode as Mode } from "../../buttonAction";
import { type Gesture, whyNot } from "../../editorRules";
import { useSay } from "../../keyNames";
import { Choices } from "./Choices";

export interface PressModeProps {
  button: EditButton;
  gesture: Gesture;
  /** What the gesture does now: a key, however it is pressed. */
  action: EditAction;
  disabled?: boolean;
  /** `join` says that it goes on with the change before, to undo both at once. */
  onChange: (action: EditAction, join?: string) => void;
}

/** How a key is pressed: once, while it is touched, until another tap or on a loop, and every how long. */
export function PressMode({ button, gesture, action, disabled, onChange }: PressModeProps) {
  const say = useSay();
  const id = useId();
  const key = onlyKey(action) ?? "";
  const mode = modeOf(action);
  const every = everyOf(action);
  /** What is written, while it is not a time that can be. */
  const [written, setWritten] = useState<string | null>(null);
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
  const modes: Mode[] = ["once", "repeat", "hold", "loop"];
  const write = (text: string) => {
    const ms = Number(text);
    const isTime = /^\d+$/.test(text) && ms >= EVERY.least && ms <= EVERY.most;
    setWritten(isTime ? null : text);
    if (isTime && ms !== every) onChange(pressed(key, mode, ms), `every:${button.id}:${gesture}`);
  };
  return (
    <>
      <Choices
        name={say.howPressed}
        options={modes.map((value) => {
          const why = whyNot(button, gesture, pressed(key, value));
          return { value, name: names[value], why: why && say[why] };
        })}
        chosen={mode}
        meaning={meanings[mode]}
        disabled={disabled}
        onChoose={(value) => {
          setWritten(null);
          onChange(pressed(key, value, every));
        }}
      />
      {(mode === "repeat" || mode === "loop") && (
        <div className="editor__field">
          <label htmlFor={id}>{say.every}</label>
          <input
            id={id}
            type="number"
            className="editor__number"
            min={EVERY.least}
            value={written ?? every}
            disabled={disabled}
            onChange={(event) => write(event.target.value)}
            onBlur={() => setWritten(null)}
          />
        </div>
      )}
    </>
  );
}
