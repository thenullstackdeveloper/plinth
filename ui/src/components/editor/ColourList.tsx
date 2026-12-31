import { useEffect, useId, useRef, useState } from "react";

import { COLOURS, propertyOf, takesOpacity } from "../../look";
import { useTexts } from "../../texts";
import { ColourField } from "./ColourField";

export interface ColourListProps {
  /** The colours the button has, by the custom properties of the panel; nothing until they are known. */
  vars?: Record<string, string>;
  /** Those of its own, by their tokens. */
  own: Record<string, string>;
  disabled?: boolean;
  /** A colour as it is changed, or null for the one of its tone; `join` says that it goes on with the change before. */
  onColour: (token: string, colour: string | null, join?: string) => void;
  /** None of its own any more. */
  onAllBack: () => void;
  /** Whether they are of a state: without its own, it has those of the button. */
  isOfState?: boolean;
  /** The one that is being changed now, by its token, or null for none. */
  onOpen?: (token: string | null) => void;
  /** Those that are not seen on it, by their tokens, which are not there to be changed. */
  without?: string[];
}

/** The colours of a button, eight but for those `without`, each with a dot if it is its own, to change one or to go back to those of its tone. */
export function ColourList({ vars, own, disabled, onColour, onAllBack, isOfState = false, onOpen, without = [] }: ColourListProps) {
  const { editor: say } = useTexts();
  const id = useId();
  const first = useRef<HTMLButtonElement>(null);
  const [open, setOpen] = useState<string | null>(null);
  const isAnyOwn = Object.keys(own).length > 0;
  /** What is being changed is known at once, and what Rust says of it a moment later. */
  const colourOf = (token: string) => own[token] ?? vars?.[propertyOf(token)];
  useEffect(() => {
    onOpen?.(open);
    return () => onOpen?.(null);
  }, [open]);
  const opened = open === null ? undefined : colourOf(open);
  return (
    <div className="colour-list" role="group" aria-labelledby={id}>
      <div className="look-panel__row">
        <span id={id} className="look-panel__label">
          {say.colours}
        </span>
        <span id={`${id}-dot`} className="colour-list__help">
          {isAnyOwn && say.dotMarksChanged}
        </span>
        <button
          type="button"
          className="settings-window__button"
          disabled={disabled || !isAnyOwn}
          onClick={() => {
            // With nothing left to go back from it is off, and the focus would be nowhere.
            first.current?.focus();
            onAllBack();
          }}
        >
          {isOfState ? say.backToItsColours : say.backToTones}
        </button>
      </div>
      <div className="colour-list__all">
        {COLOURS.filter(([, token]) => !without.includes(token)).map(([name, token], at) => {
          const colour = colourOf(token);
          const isOwn = token in own;
          return (
            <button
              key={token}
              ref={at === 0 ? first : undefined}
              type="button"
              className="colour-list__one"
              data-changed={isOwn || undefined}
              aria-describedby={isOwn ? `${id}-dot` : undefined}
              disabled={disabled || colour === undefined}
              onClick={() => setOpen(token)}
            >
              <span className="colour-list__swatch">
                <span style={{ backgroundColor: colour }} />
              </span>
              <span className="colour-list__name">{say.colourNames[name]}</span>
            </button>
          );
        })}
      </div>
      {open !== null && opened !== undefined && (
        <ColourField
          token={open}
          colour={opened}
          isOwn={open in own}
          back={isOfState ? say.backToButton : undefined}
          takesOpacity={takesOpacity(open)}
          onColour={(colour, join) => onColour(open, colour, join)}
          onBack={() => onColour(open, null)}
          onClose={() => setOpen(null)}
        />
      )}
    </div>
  );
}
