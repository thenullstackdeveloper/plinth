import { useId, useRef, useState } from "react";

import type { EditButton, EditorImage, Look } from "../../adapters/panelApi";
import { useSay } from "../../keyNames";
import { pictureKey } from "../../look";
import { ButtonIcon } from "./ButtonIcon";
import { IconPicker } from "./IconPicker";
import { Sign } from "./Signs";

export interface LookPanelProps {
  button: EditButton;
  /** The images there are, by their `pictureKey`. */
  images: Record<string, EditorImage>;
  /** Whether it is only to be read. */
  readOnly: boolean;
  /** The button as it is after a change; `join` says that it goes on with the change before. */
  onChange: (button: EditButton, join?: string) => void;
  /** The drawing of a picture that was just chosen, by its `pictureKey`. */
  onPicture: (key: string, image: EditorImage) => void;
}

/** What a row of the look needs: the look there is, and how to change it. */
type RowProps = Pick<LookPanelProps, "images" | "readOnly" | "onPicture"> & { look: Look; onLook: (look: Look) => void };

/** The icon there is, to choose another one or to take it away. */
function IconRow({ look, images, readOnly, onLook, onPicture }: RowProps) {
  const say = useSay();
  const id = useId();
  const choose = useRef<HTMLButtonElement>(null);
  const [isChoosing, setIsChoosing] = useState(false);
  const { icon } = look;
  const name = icon === null ? say.noIcon : pictureKey(icon);
  return (
    <div className="look-panel__row look-panel__icon" role="group" aria-labelledby={id}>
      <span id={id} className="look-panel__label">
        {say.icon}
      </span>
      <span className="look-panel__tile">
        <ButtonIcon image={icon === null ? undefined : images[pictureKey(icon)]} />
      </span>
      <span className="look-panel__what" title={name}>
        {name}
      </span>
      <button
        ref={choose}
        type="button"
        className="settings-window__button"
        disabled={readOnly}
        onClick={() => setIsChoosing(true)}
      >
        {say.chooseIt}
      </button>
      <button
        type="button"
        className="settings-window__button look-panel__remove"
        aria-label={say.removeIcon}
        title={say.removeIcon}
        disabled={readOnly || icon === null}
        onClick={() => {
          // With nothing left to take away it is off, and the focus would be nowhere.
          choose.current?.focus();
          onLook({ ...look, icon: null });
        }}
      >
        <Sign name="remove" />
      </button>
      {isChoosing && (
        <IconPicker
          chosen={icon?.kind === "named" ? icon.name : null}
          onPick={(name, image) => {
            const picked = { kind: "named", name } as const;
            onPicture(pictureKey(picked), image);
            onLook({ ...look, icon: picked });
          }}
          onClose={() => setIsChoosing(false)}
        />
      )}
    </div>
  );
}

/** How a button looks, to change it: a row for each thing. */
export function LookPanel({ button, onChange, ...rest }: LookPanelProps) {
  return <IconRow {...rest} look={button.look} onLook={(look) => onChange({ ...button, look })} />;
}
