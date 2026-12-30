import { useId, useLayoutEffect, useRef, useState } from "react";

import { chordKeys, KEY_GROUPS, keyName, MODIFIERS, useSay } from "../../keyNames";

export interface KeyPickerProps {
  /** The key there is, as the template writes it; empty for none yet. */
  keys: string;
  /** Another key, or the same one with other modifiers. */
  onKeys: (keys: string) => void;
  onClose: () => void;
}

/**
 * Every key a template can have, by groups and with a search, and the modifiers that go with it: for what a
 * keyboard does not have, or Windows does not let through. A key closes the list; a modifier changes the key
 * there is and leaves it open.
 */
export function KeyPicker({ keys, onKeys, onClose }: KeyPickerProps) {
  const say = useSay();
  const dialog = useRef<HTMLDialogElement>(null);
  const id = useId();
  const [looked, setLooked] = useState("");
  const chord = chordKeys(keys);
  const key = chord.at(-1);
  const [held, setHeld] = useState(() => chord.slice(0, -1));
  // Closed while it is still in the page, it gives the focus back to what opened it.
  useLayoutEffect(() => {
    const open = dialog.current;
    open?.showModal();
    return () => open?.close();
  }, []);

  /** `key` with `modifiers`, in the order they are written. One is not held with itself. */
  const together = (key: string, modifiers: string[]) =>
    [...MODIFIERS.filter((name) => modifiers.includes(name) && name !== key), key].join("+");
  const hold = (name: string) => {
    const next = held.includes(name) ? held.filter((one) => one !== name) : [...held, name];
    setHeld(next);
    if (key !== undefined) onKeys(together(key, next));
  };
  const wanted = looked.trim().toLowerCase();
  const isFound = (name: string) => name.includes(wanted) || keyName(name, say).toLowerCase().includes(wanted);
  const groups = KEY_GROUPS.map((group) => ({ ...group, keys: group.keys.filter(isFound) })).filter(
    (group) => group.keys.length > 0,
  );
  return (
    <dialog
      ref={dialog}
      className="key-picker"
      aria-label={say.chooseKey}
      onCancel={(event) => {
        event.preventDefault();
        onClose();
      }}
    >
      <div className="key-picker__head">
        <input
          type="search"
          className="editor__search"
          aria-label={say.searchKey}
          placeholder={say.searchKey}
          value={looked}
          onChange={(event) => setLooked(event.target.value)}
        />
        <button type="button" className="settings-window__button" onClick={onClose}>
          {say.close}
        </button>
      </div>
      <div className="key-picker__held" role="group" aria-labelledby={`${id}-held`}>
        <span id={`${id}-held`}>{say.togetherWith}</span>
        {MODIFIERS.map((name) => (
          <button
            key={name}
            type="button"
            className="key-picker__key"
            aria-pressed={held.includes(name)}
            onClick={() => hold(name)}
          >
            {keyName(name, say)}
          </button>
        ))}
      </div>
      <div className="key-picker__groups">
        {groups.map((group) => (
          <div key={group.id} role="group" aria-labelledby={`${id}-${group.id}`}>
            <p id={`${id}-${group.id}`} className="key-picker__title">
              {say.keyGroups[group.id]}
            </p>
            <div className="key-picker__keys">
              {group.keys.map((name) => (
                <button
                  key={name}
                  type="button"
                  className="key-picker__key"
                  data-chosen={name === key || undefined}
                  onClick={() => {
                    onKeys(together(name, held));
                    onClose();
                  }}
                >
                  {keyName(name, say)}
                </button>
              ))}
            </div>
          </div>
        ))}
        {groups.length === 0 && <p className="editor__hint">{say.noKeyFound}</p>}
      </div>
    </dialog>
  );
}
