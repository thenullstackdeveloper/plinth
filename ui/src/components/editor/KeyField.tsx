import { type KeyboardEvent, useEffect, useRef, useState } from "react";

import { chordNames } from "../../actionSummary";
import { isModifier, keyOf } from "../../keyCapture";
import { useTexts } from "../../texts";

export interface KeyFieldProps {
  /** The key there is, as the template writes it (`shift+m`); empty for none yet. */
  keys: string;
  disabled?: boolean;
  /** A key was pressed: it takes the place of the one there was. */
  onKeys: (keys: string) => void;
}

/**
 * A key, which is changed by pressing on it and then the new one, alone or with its modifiers. While it
 * waits every key is taken and does nothing else in the window; a press anywhere else, or on it again,
 * leaves the one there was. A key that cannot be used says so and changes nothing.
 */
export function KeyField({ keys, disabled = false, onKeys }: KeyFieldProps) {
  const { editor: say } = useTexts();
  const [waiting, setWaiting] = useState(false);
  const [note, setNote] = useState<string | null>(null);
  /** The modifier that went down last with no key after it: let go, it is the key. */
  const alone = useRef<string | null>(null);
  /** The key that was taken, until it is let go: held, it goes on coming, and F5 would load the window again. */
  const taken = useRef<string | null>(null);

  const start = () => {
    alone.current = null;
    setNote(null);
    setWaiting((was) => !was);
  };
  // Another window in front does not take the focus from the button.
  useEffect(() => {
    if (!waiting) return;
    const stop = () => setWaiting(false);
    window.addEventListener("blur", stop);
    return () => window.removeEventListener("blur", stop);
  }, [waiting]);

  const take = (event: KeyboardEvent) => {
    if (!waiting && event.code !== taken.current) return;
    event.preventDefault();
    event.stopPropagation();
    if (!waiting) {
      if (event.type === "keyup") taken.current = null;
      return;
    }
    // The key that started it, still down.
    if (event.repeat) return;
    if (event.type === "keyup" && alone.current !== event.code) return;
    if (event.type === "keydown") alone.current = isModifier(event.code) ? event.code : null;
    const captured = keyOf(event.nativeEvent);
    if (captured.kind === "waiting") return;
    taken.current = event.type === "keyup" ? null : event.code;
    setWaiting(false);
    if (captured.kind === "keys") onKeys(captured.keys);
    else setNote(captured.kind === "altgr" ? say.altGr : say.unknown);
  };

  const names = keys === "" ? [] : chordNames(keys, say);
  return (
    <div className="key-field">
      <button
        type="button"
        className="key-field__key"
        aria-label={waiting ? say.pressing : `${say.pressNew}: ${names.length === 0 ? say.choose : names.join(" + ")}`}
        data-waiting={waiting || undefined}
        disabled={disabled}
        onClick={start}
        onKeyDown={take}
        onKeyUp={take}
        onBlur={() => {
          taken.current = null;
          setWaiting(false);
        }}
      >
        {waiting && say.pressing}
        {!waiting && names.length === 0 && say.choose}
        {!waiting &&
          names.map((name, index) => (
            <span key={name}>
              {index > 0 && " + "}
              <kbd>{name}</kbd>
            </span>
          ))}
      </button>
      {note !== null && (
        <p className="editor__note" role="status">
          {note}
        </p>
      )}
    </div>
  );
}
