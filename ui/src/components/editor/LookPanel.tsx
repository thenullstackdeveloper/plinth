import { useId, useRef, useState } from "react";

import type { EditButton, EditorImage, Look, LooksDto } from "../../adapters/panelApi";
import type { Size } from "../../buttonPlaces";
import { useSay } from "../../keyNames";
import { lookOf, newPicture, pictureKey, pictureName, PRESSED, withColour } from "../../look";
import { ButtonIcon } from "./ButtonIcon";
import { ButtonSize } from "./ButtonSize";
import { ColourList } from "./ColourList";
import { IconPicker } from "./IconPicker";
import { LookWarnings } from "./LookWarnings";
import { MadeSmaller, PictureField, usePicked } from "./PictureField";
import { Sign } from "./Signs";
import { TonePicker } from "./TonePicker";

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
  /** The button is to be of another size. */
  onSize?: (size: Size) => void;
  /** How the buttons look, as Rust said last. */
  looks?: LooksDto | null;
  /** Whether the colour it has while it is touched is being chosen. */
  onTouched?: (isTouched: boolean) => void;
}

/** What a row of the look needs: the look there is, and how to change it. */
type RowProps = Pick<LookPanelProps, "images" | "readOnly" | "onPicture"> & { look: Look; onLook: (look: Look) => void };

/** The icon there is, to choose another one or to take it away. */
function IconRow({ look, vars, images, readOnly, onLook, onPicture }: RowProps & { vars?: Record<string, string> }) {
  const say = useSay();
  const id = useId();
  const choose = useRef<HTMLButtonElement>(null);
  const [isChoosing, setIsChoosing] = useState(false);
  const { icon } = look;
  const [picked, setPicked] = usePicked(icon);
  const name = icon === null ? say.noIcon : pictureName(icon);
  return (
    <>
      <div className="look-panel__row look-panel__icon" role="group" aria-labelledby={id}>
        <span id={id} className="look-panel__label">
          {say.icon}
        </span>
        <span className="look-panel__tile" style={vars}>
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
            onFile={(picked) => {
              const picture = newPicture(picked);
              setPicked(picked);
              onPicture(pictureKey(picture), { uri: picked.uri, mask: false });
              onLook({ ...look, icon: picture });
            }}
            onClose={() => setIsChoosing(false)}
          />
        )}
      </div>
      <MadeSmaller picked={picked} />
    </>
  );
}

/** Whether its name is seen on it. */
function NameRow({ look, readOnly, onLook }: Pick<RowProps, "look" | "readOnly" | "onLook">) {
  const say = useSay();
  const id = useId();
  return (
    <div className="look-panel__row" role="group" aria-labelledby={id}>
      <span id={id} className="look-panel__label">
        {say.name}
      </span>
      <label className="look-panel__check">
        <input
          type="checkbox"
          checked={!look.hideLabel}
          disabled={readOnly}
          onChange={(event) => onLook({ ...look, hideLabel: !event.target.checked })}
        />
        {say.showName}
      </label>
    </div>
  );
}

/** The tone, the colours and what of them reads badly. */
function ColourRows({ button, looks = null, readOnly, onChange, onTouched }: LookPanelProps) {
  const say = useSay();
  const id = useId();
  const { look } = button;
  const shown = lookOf(looks, button.id);
  const put = (look: Look, join?: string) => onChange({ ...button, look }, join);
  return (
    <>
      <div className="look-panel__row" role="group" aria-labelledby={id}>
        <span id={id} className="look-panel__label">
          {say.tone}
        </span>
        <TonePicker tones={looks?.tones ?? {}} chosen={look.tone} disabled={readOnly} onPick={(tone) => put({ ...look, tone })} />
      </div>
      <ColourList
        vars={shown?.vars}
        own={look.style}
        disabled={readOnly}
        onColour={(token, colour, join) =>
          // By the button and its state too, though only the button itself is changed here.
          put(withColour(look, token, colour), join && `colour:${button.id}::${join}`)
        }
        onAllBack={() => put({ ...look, style: {} })}
        onOpen={(token) => onTouched?.(token === PRESSED)}
      />
      <LookWarnings look={look} failures={shown?.failures ?? []} />
    </>
  );
}

/**
 * How a button looks, to change it: a row for each thing. What it cannot have is not there, and a line says why:
 * one of the sidebar has no image, size, tone or colours of its own, and the one that quits has nothing but its size.
 */
export function LookPanel(props: LookPanelProps) {
  const { button, images, readOnly, onChange, onPicture, onSize = () => {}, looks = null } = props;
  const say = useSay();
  const isInSidebar = button.place.kind === "sidebar";
  const quits = button.tap?.kind === "app" && button.tap.action === "app.quit";
  const why = quits ? (isInSidebar ? say.quitSame : say.quitSize) : isInSidebar ? say.onlyInPages : null;
  const row = { look: button.look, readOnly, onLook: (look: Look) => onChange({ ...button, look }) };
  return (
    <>
      {!quits && (
        <>
          <IconRow {...row} vars={lookOf(looks, button.id)?.vars} images={images} onPicture={onPicture} />
          {!isInSidebar && (
            <PictureField
              image={button.look.image}
              images={images}
              readOnly={readOnly}
              onImage={(image) => onChange({ ...button, look: { ...button.look, image } })}
              onPicture={onPicture}
            />
          )}
          <NameRow {...row} />
        </>
      )}
      {!isInSidebar && <ButtonSize button={button} disabled={readOnly} onSize={onSize} />}
      {why !== null && <p className="editor__hint look-panel__why">{why}</p>}
      {!quits && (isInSidebar ? <LookWarnings look={button.look} failures={[]} /> : <ColourRows {...props} />)}
    </>
  );
}
