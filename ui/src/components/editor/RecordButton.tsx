import { useEffect, useRef, useState } from "react";

import { isModifier, keyOf } from "../../keyCapture";
import { useSay } from "../../keyNames";

export interface RecordButtonProps {
  /** Whether one more key fits. */
  hasRoom: boolean;
  disabled?: boolean;
  /** A key was pressed, as a template writes it. `join` is the same for all of a recording. */
  onKey: (key: string, join: string) => void;
  /** Why the last key was not taken; null once another one is, or it starts again. */
  onRefused: (why: "unknown" | "altGr" | null) => void;
}

/** So that two recordings in a row are two steps to undo. */
let recordings = 0;

/**
 * Adds each key that is pressed, until it is pressed again, the focus goes or nothing more fits. While it
 * records, every key is taken and does nothing else in the window; the last one, until it is let go.
 */
export function RecordButton({ hasRoom, disabled, onKey, onRefused }: RecordButtonProps) {
  const say = useSay();
  const [isRecording, setRecording] = useState(false);
  const isOn = isRecording && hasRoom;
  const state = useRef({ isOn, onKey, onRefused });
  state.current = { isOn, onKey, onRefused };
  /** The keys that are down since they were taken. */
  const down = useRef(new Set<string>());
  /** The modifier that went down last with no key after it: let go, it is the key. */
  const alone = useRef<string | null>(null);

  useEffect(() => {
    const held = down.current;
    const take = (event: KeyboardEvent) => {
      const { isOn, onKey, onRefused } = state.current;
      if (!isOn && !held.has(event.code)) return;
      event.preventDefault();
      event.stopPropagation();
      const isDown = event.type === "keydown";
      const isNew = isDown && !held.has(event.code);
      if (isDown) held.add(event.code);
      else held.delete(event.code);
      if (!isOn || (isDown && !isNew)) return;
      if (!isDown && alone.current !== event.code) return;
      alone.current = isDown && isModifier(event.code) ? event.code : null;
      const captured = keyOf(event);
      if (captured.kind === "waiting") return;
      onRefused(captured.kind === "keys" ? null : captured.kind === "altgr" ? "altGr" : "unknown");
      if (captured.kind === "keys") onKey(captured.keys, `record:${recordings}`);
    };
    const stop = () => {
      held.clear();
      setRecording(false);
    };
    window.addEventListener("keydown", take, true);
    window.addEventListener("keyup", take, true);
    window.addEventListener("blur", stop);
    return () => {
      window.removeEventListener("keydown", take, true);
      window.removeEventListener("keyup", take, true);
      window.removeEventListener("blur", stop);
    };
  }, []);
  useEffect(() => {
    if (!hasRoom) setRecording(false);
  }, [hasRoom]);

  return (
    <button
      type="button"
      className="settings-window__button record-button"
      aria-pressed={isOn}
      disabled={disabled || !hasRoom}
      onClick={() => {
        if (!isOn) recordings += 1;
        alone.current = null;
        onRefused(null);
        setRecording(!isOn);
      }}
      onBlur={() => {
        setRecording(false);
        onRefused(null);
      }}
    >
      {isOn ? say.stopRecording : say.recordKeys}
    </button>
  );
}
