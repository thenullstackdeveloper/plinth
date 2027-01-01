import { useId, useRef, useState } from "react";

import type { EditButton, EditorImage, Look, LooksDto } from "../../adapters/panelApi";
import type { Size } from "../../buttonPlaces";
import { changedFace, faceOf, hasOwn, isOnOfTemplate, isPanelToggle, shownFace } from "../../buttonStates";
import { useSay } from "../../keyNames";
import { DISC, drawingOfPicked, isQuit, lookOf, newPicture, pictureKey, PRESSED, withColour } from "../../look";
import { glassOf } from "../../widgets";
import { ButtonSize } from "./ButtonSize";
import { ColourList } from "./ColourList";
import { IconPicker } from "./IconPicker";
import { LookWarnings } from "./LookWarnings";
import { MadeSmaller, PictureField, PictureShown, usePicked } from "./PictureField";
import { Sign } from "./Signs";
import { TonePicker } from "./TonePicker";

export interface LookPanelProps {
  button: EditButton;
  /** The state of the button that is chosen, or null for the button itself. */
  face?: number | null;
  /** The button in the text the draft is made of. */
  before?: EditButton;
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
  /** Whether there is a picture behind the button, which is on a page: its own, that of every page or that of the panel. */
  isOverBackground?: boolean;
}

/**
 * What a row of the look needs: the look there is, and how to change it. In a state, `ofButton` is that of the
 * button, which is seen where the state has nothing of its own.
 */
type RowProps = Pick<LookPanelProps, "images" | "readOnly" | "onPicture"> & {
  look: Look;
  ofButton?: Look;
  onLook: (look: Look) => void;
};

/** The icon there is, to choose another one or to take it away. */
function IconRow({ look, ofButton, vars, images, readOnly, onLook, onPicture }: RowProps & { vars?: Record<string, string> }) {
  const say = useSay();
  const id = useId();
  const choose = useRef<HTMLButtonElement>(null);
  const [isChoosing, setIsChoosing] = useState(false);
  const { icon } = look;
  const [picked, setPicked] = usePicked(icon);
  const seen = icon ?? ofButton?.icon ?? null;
  const remove = ofButton === undefined ? say.removeIcon : say.backToButton;
  return (
    <>
      <div className="look-panel__row look-panel__icon" role="group" aria-labelledby={id}>
        <span id={id} className="look-panel__label">
          {say.icon}
        </span>
        <PictureShown picture={icon} ofButton={ofButton?.icon} none={say.noIcon} images={images} vars={vars} />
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
          aria-label={remove}
          title={remove}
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
            chosen={seen?.kind === "named" ? seen.name : null}
            onPick={(name, image) => {
              const picked = { kind: "named", name } as const;
              onPicture(pictureKey(picked), image);
              onLook({ ...look, icon: picked });
            }}
            onFile={(picked) => {
              const picture = newPicture(picked);
              setPicked(picked);
              onPicture(pictureKey(picture), drawingOfPicked(picked));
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

/** What the button writes of its look, or its state `face`. */
const ownLook = (button: EditButton, face: number | null): Look => (face === null ? button.look : faceOf(button, face).look);

/** Whether `face` is what the lock or the mouse guard is while it is on. */
const isOn = (button: EditButton, face: number | null): face is number =>
  face !== null && isPanelToggle(button.tap) && faceOf(button, face).value === "on";

/** The tone, the colours and what of them reads badly. */
function ColourRows({ button, face = null, before, looks = null, readOnly, onChange, onTouched, isOverBackground }: LookPanelProps) {
  const say = useSay();
  const id = useId();
  const look = ownLook(button, face);
  const shown = lookOf(looks, button.id, face);
  const seen = shownFace(button, face).look;
  /** The picture the template puts behind its widget, over which nothing is measured either. */
  const glass = glassOf(looks, button);
  const put = (look: Look, join?: string) => onChange(changedFace(button, face, { look }, before), join);
  return (
    <>
      <div className="look-panel__row" role="group" aria-labelledby={id}>
        <span id={id} className="look-panel__label">
          {say.tone}
        </span>
        <TonePicker tones={looks?.tones ?? {}} chosen={look.tone} ofButton={face === null ? undefined : button.look.tone} disabled={readOnly} onPick={(tone) => put({ ...look, tone })} />
      </div>
      <ColourList
        vars={shown?.vars}
        own={look.style}
        disabled={readOnly}
        onColour={(token, colour, join) =>
          put(withColour(look, token, colour), join && `colour:${button.id}:${face ?? ""}:${join}`)
        }
        onAllBack={() => put({ ...look, style: {} })}
        isOfState={face !== null}
        onOpen={(token) => onTouched?.(token === PRESSED)}
        // Without an icon there is no disc behind it.
        without={isOn(button, face) ? [PRESSED] : button.widget != null ? [DISC] : undefined}
      />
      {isOn(button, face) && <p className="editor__hint">{say.onNotPressed}</p>}
      <LookWarnings
        look={glass == null ? seen : { ...seen, image: { kind: "file", path: glass } }}
        failures={shown?.failures ?? []}
        isOverBackground={isOverBackground}
        overPanelImage={shown?.overImage}
        sameWhenOn={shown?.sameWhenOn}
        quits={isQuit(button.tap)}
        hasWidget={button.widget != null}
      />
    </>
  );
}

/**
 * How a button looks, to change it: a row for each thing, the same for all of them but its size, which one of the
 * sidebar does not have: a line says why.
 * A state has what it writes over that of the button, and neither a size nor whether its name is seen.
 */
export function LookPanel(props: LookPanelProps) {
  const { button, face = null, before, images, readOnly, onChange, onPicture, onSize = () => {}, looks = null } = props;
  const say = useSay();
  const isInSidebar = button.place.kind === "sidebar";
  const isState = face !== null;
  const look = ownLook(button, face);
  const onLook = (look: Look) => onChange(changedFace(button, face, { look }, before));
  // With how it is off written too, the rest is what both have.
  const isRestAsOff = isOn(button, face) && hasOwn(faceOf(button, face)) && !button.faces.some(({ value }) => value === "off");
  const ofState = isOnOfTemplate(button) ? say.onOfTemplate : isRestAsOff ? say.restAsOff : say.lookOfState;
  const hasWidget = button.widget != null;
  const row = { look, ofButton: isState ? button.look : undefined, readOnly, onLook };
  return (
    <>
      {/* A widget has its drawing in the place of the icon. */}
      {!hasWidget && <IconRow {...row} vars={lookOf(looks, button.id, face)?.vars} images={images} onPicture={onPicture} />}
      <PictureField
        image={look.image}
        ofButton={row.ofButton?.image}
        images={images}
        readOnly={readOnly}
        onImage={(image) => onLook({ ...look, image })}
        onPicture={onPicture}
      />
      {!isState && <NameRow {...row} />}
      {!isInSidebar && !isState && <ButtonSize button={button} disabled={readOnly} onSize={onSize} />}
      {isState && <p className="editor__hint look-panel__why">{ofState}</p>}
      {isInSidebar && !isState && <p className="editor__hint look-panel__why">{say.onlyInPages}</p>}
      <ColourRows {...props} />
    </>
  );
}
