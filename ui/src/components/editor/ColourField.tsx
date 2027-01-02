import { useId, useLayoutEffect, useRef, useState } from "react";

import { COLOURS } from "../../look";
import { useTexts } from "../../texts";
import { NumberField } from "./Fields";

export interface ColourFieldProps {
  /** The token it is the colour of, or what else it is known by. */
  token: string;
  /** What it is called, if it is none of the eight of a button. */
  name?: string;
  /** The colour there is, as `#rrggbb` or `#rrggbbaa`. */
  colour: string;
  /** Whether it is one of its own. */
  isOwn: boolean;
  /** Whether it can be translucent. */
  takesOpacity: boolean;
  /** The colour as it is changed; `join` says that it goes on with the change before. */
  onColour: (colour: string, join?: string) => void;
  /** What going back is called, if it is not to the one of its tone. */
  back?: string;
  onBack: () => void;
  onClose: () => void;
}

/** A colour as the format writes it: with eight figures only if it is not opaque. */
const written = (rgb: string, alpha: number): string =>
  rgb.toLowerCase() + (alpha === 255 ? "" : alpha.toString(16).padStart(2, "0"));

/** One colour of a button, to change it with the picker of the system, by its code and its opacity. */
export function ColourField({ token, name: called, colour, isOwn, takesOpacity, back, onColour, onBack, onClose }: ColourFieldProps) {
  const { editor: say } = useTexts();
  const id = useId();
  const dialog = useRef<HTMLDialogElement>(null);
  const picker = useRef<HTMLInputElement>(null);
  /** What is written as the code, while it is not one. */
  const [code, setCode] = useState<string | null>(null);
  // Closed while it is still in the page, it gives the focus back to what opened it.
  useLayoutEffect(() => {
    const open = dialog.current;
    open?.showModal();
    return () => open?.close();
  }, []);

  const rgb = colour.slice(0, 7).toLowerCase();
  const alpha = colour.length === 9 ? parseInt(colour.slice(7), 16) : 255;
  /** Another colour is as opaque as the one there was. One nobody chose and nobody sees, as most halos, comes in sight. */
  const change = (rgb: string, join?: string) => onColour(written(rgb, alpha === 0 && !isOwn ? 255 : alpha), join);
  const write = (text: string) => {
    const [, figures] = /^#?([0-9a-f]{6})$/i.exec(text.trim()) ?? [];
    setCode(figures === undefined ? text : null);
    // The one of the tone, written by its code, is one of its own: it stays when the tone changes.
    if (figures !== undefined && (!isOwn || `#${figures.toLowerCase()}` !== rgb)) change(`#${figures}`, `${token}/code`);
  };
  const ofButton = COLOURS.find(([, one]) => one === token)?.[0];
  const name = called ?? (ofButton === undefined ? token : say.colourNames[ofButton]);
  return (
    <dialog
      ref={dialog}
      className="colour-field"
      aria-labelledby={`${id}-name`}
      onCancel={(event) => {
        event.preventDefault();
        onClose();
      }}
    >
      <div className="colour-field__row">
        <span id={`${id}-name`} className="colour-field__name">
          {name}
        </span>
        <button type="button" className="settings-window__button" onClick={onClose}>
          {say.close}
        </button>
      </div>
      <div className="colour-field__row">
        <input
          ref={picker}
          type="color"
          className="colour-field__picker"
          aria-label={say.colour}
          title={say.colour}
          value={rgb}
          onChange={(event) => change(event.target.value, token)}
        />
        <label htmlFor={`${id}-code`}>{say.colourCode}</label>
        <input
          id={`${id}-code`}
          type="text"
          className="editor__number colour-field__code"
          spellCheck={false}
          autoComplete="off"
          value={code ?? rgb}
          onChange={(event) => write(event.target.value)}
          onBlur={() => setCode(null)}
        />
        {takesOpacity && (
          <NumberField
            name={say.opacity}
            value={Math.round((alpha / 255) * 100)}
            least={0}
            most={100}
            unit="%"
            onNumber={(many) => onColour(written(rgb, Math.round((many / 100) * 255)), `${token}/opacity`)}
          />
        )}
      </div>
      <button
        type="button"
        className="settings-window__button"
        disabled={!isOwn}
        onClick={() => {
          // With nothing left to go back from it is off, and the focus would be nowhere.
          picker.current?.focus();
          onBack();
        }}
      >
        {back ?? say.backToTone}
      </button>
    </dialog>
  );
}
