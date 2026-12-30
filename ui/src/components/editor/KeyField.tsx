import { type KeyboardEvent, useEffect, useRef, useState } from "react";

import { isModifier, keyOf } from "../../keyCapture";
import { chordNames, useSay } from "../../keyNames";
import { KeyPicker } from "./KeyPicker";
import { Sign } from "./Signs";

export interface KeyFieldProps {
  /** The key there is, as the template writes it (`shift+m`); empty for none yet. */
  keys: string;
  disabled?: boolean;
  /** Whether it shares a line with more things: the way to the list is a sign. */
  isShort?: boolean;
  /** Whether it waits for a key from the start. */
  isAsking?: boolean;
  /** It was left with no key taken: the focus went out of it, or it was pressed again. */
  onGiveUp?: () => void;
  /** A key was pressed: it takes the place of the one there was. */
  onKeys: (keys: string) => void;
}

/**
 * A key, which is changed by pressing on it and then the new one, alone or with its modifiers. While it
 * waits every key is taken and does nothing else in the window; a press anywhere else, or on it again,
 * leaves the one there was. A key that cannot be used says so and changes nothing.
 */
export function KeyField({ keys, disabled = false, isShort = false, isAsking = false, onGiveUp, onKeys }: KeyFieldProps) {
  const say = useSay();
  const [waiting, setWaiting] = useState(isAsking);
  const field = useRef<HTMLButtonElement>(null);
  /** Why the last key was not taken, and the one to use in its place, if there is one. */
  const [note, setNote] = useState<{ why: "unknown" | "altGr"; instead?: string } | null>(null);
  const [choosing, setChoosing] = useState(false);
  /** The modifier that went down last with no key after it: let go, it is the key. */
  const alone = useRef<string | null>(null);
  /** The key that was taken, until it is let go: held, it goes on coming, and F5 would load the window again. */
  const taken = useRef<string | null>(null);

  const start = () => {
    alone.current = null;
    setNote(null);
    if (waiting) onGiveUp?.();
    setWaiting(!waiting);
  };
  // It is drawn to be pressed at once.
  useEffect(() => {
    if (isAsking) field.current?.focus();
  }, [isAsking]);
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
    else if (captured.kind === "altgr") setNote({ why: "altGr", instead: `ctrl+alt+${captured.key}` });
    else setNote({ why: "unknown" });
  };

  const names = keys === "" ? [] : chordNames(keys, say);
  return (
    <div
      className="key-field"
      onBlur={(event) => {
        if (!event.currentTarget.contains(event.relatedTarget)) onGiveUp?.();
      }}
    >
      <button
        ref={field}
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
      <button
        type="button"
        className={isShort ? "step-row__tool" : "settings-window__button"}
        aria-label={isShort ? say.fromList : undefined}
        title={isShort ? say.fromList : undefined}
        disabled={disabled}
        onClick={() => {
          setNote(null);
          setChoosing(true);
        }}
      >
        {isShort ? <Sign name="list" /> : say.fromList}
      </button>
      {choosing && <KeyPicker keys={keys} onKeys={onKeys} onClose={() => setChoosing(false)} />}
      {note !== null && (
        <p className="editor__note" role="status">
          {say[note.why]}
        </p>
      )}
      {note?.instead !== undefined && (
        <button
          type="button"
          className="settings-window__button"
          onClick={() => {
            onKeys(note.instead ?? "");
            setNote(null);
          }}
        >
          {say.useInstead(chordNames(note.instead, say).join(" + "))}
        </button>
      )}
    </div>
  );
}
