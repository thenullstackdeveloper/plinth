import { type FocusEvent, useId, useLayoutEffect, useRef, useState } from "react";

import type { EditorImage, PartValue, WidgetCardDto, WidgetColours } from "../../adapters/panelApi";
import { contrastSaid } from "../../contrast";
import { useSay } from "../../keyNames";
import { drawingOfPicked, newPicture, pictureKey } from "../../look";
import { useNumbers } from "../../texts";
import { timesOf } from "../../widgets";
import { ReasonText } from "../ReasonText";
import { ColourField } from "./ColourField";
import { MadeSmaller, PictureShown, usePick, usePicked } from "./PictureField";
import { Sign } from "./Signs";

export interface WidgetPartsProps {
  card: WidgetCardDto;
  /** The look of the button, whose parts these are. */
  look: WidgetCardDto["looks"][number];
  /** Those the template writes, by their names. */
  parts: Record<string, PartValue>;
  /** How each colour is painted and which ones are not seen; nothing until it is known. */
  colours?: WidgetColours;
  /** How many keys of the template have that look. */
  keys: number;
  /** The images there are, by their `pictureKey`. */
  images: Record<string, EditorImage>;
  /** Whether it is only to be read. */
  readOnly: boolean;
  /** A part as it is changed, or null for the one the widget comes with; `join` says that it goes on with the change before. */
  onPart: (part: string, value: PartValue | null, join?: string) => void;
  /** All of them as the widget comes. */
  onAllBack: () => void;
  /** The drawing of a picture that was just chosen, by its `pictureKey`. */
  onPicture: (key: string, image: EditorImage) => void;
}

type Part = WidgetPartsProps["look"]["parts"][number];

/** What a part needs: itself, what the template writes for it, and how to change it. */
type OneProps = Pick<WidgetPartsProps, "images" | "onPicture"> & {
  part: Part;
  value: PartValue | undefined;
  disabled: boolean;
  onValue: (value: PartValue | null, join?: string) => void;
};

/** A text is opaque, as that of any other button. */
const takesOpacity = ({ id }: Part): boolean => !/^text(_|$)/.test(id);

/** The way back of a part, which is there only while the template changes it. */
function Back({ part, value, disabled, onBack }: Pick<OneProps, "part" | "value" | "disabled"> & { onBack: () => void }) {
  const say = useSay();
  if (value === undefined) return null;
  const name = say.partBack(part.label);
  return (
    <button type="button" className="settings-window__button widget-parts__back" aria-label={name} title={name} disabled={disabled} onClick={onBack}>
      <Sign name="back" />
    </button>
  );
}

/** A colour: a swatch of it, as it is painted, that opens its dialog. */
function ColourPart({ part, value, painted, join, disabled, onValue }: OneProps & { painted?: string; join: string }) {
  const say = useSay();
  const id = useId();
  const [isOpen, setIsOpen] = useState(false);
  // What is being changed is known at once, and what Rust says of it a moment later.
  const colour = value?.kind === "colour" ? value.colour : painted;
  return (
    <div className="widget-parts__one" role="group" aria-labelledby={`${id}-name`} data-part={part.id}>
      <button
        type="button"
        className="colour-list__one widget-parts__colour"
        aria-description={colour}
        disabled={disabled || colour === undefined}
        onClick={() => setIsOpen(true)}
      >
        <span className="colour-list__swatch">
          <span style={{ backgroundColor: colour }} />
        </span>
        <span id={`${id}-name`}>{part.label}</span>
      </button>
      <Back part={part} value={value} disabled={disabled} onBack={() => onValue(null)} />
      {isOpen && colour !== undefined && (
        <ColourField
          token={join}
          name={part.label}
          colour={colour}
          isOwn={value !== undefined}
          back={say.backToBuiltIn}
          takesOpacity={takesOpacity(part)}
          onColour={(colour, join) => onValue({ kind: "colour", colour }, join)}
          onBack={() => onValue(null)}
          onClose={() => setIsOpen(false)}
        />
      )}
    </div>
  );
}

/** A picture of the key: one of the user's, or none. */
function PicturePart({ part, value, images, disabled, onValue, onPicture }: OneProps) {
  const say = useSay();
  const id = useId();
  const picture = value?.kind === "image" ? value.image : null;
  const [picked, setPicked] = usePicked(picture);
  const { pick, refused, forget } = usePick("image", (picked) => {
    const picture = newPicture(picked);
    setPicked(picked);
    onPicture(pictureKey(picture), drawingOfPicked(picked));
    onValue({ kind: "image", image: picture });
  });
  return (
    <div className="widget-parts__one widget-parts__picture look-panel__image" role="group" aria-labelledby={`${id}-name`} data-part={part.id}>
      <span id={`${id}-name`}>{part.label}</span>
      {picture !== null && <PictureShown picture={picture} none="" images={images} />}
      <button
        id={`${id}-choose`}
        type="button"
        className="settings-window__button widget-parts__choose"
        aria-labelledby={`${id}-name ${id}-choose`}
        disabled={disabled}
        onClick={() => void pick()}
      >
        {say.chooseIt}
      </button>
      <Back
        part={part}
        value={value}
        disabled={disabled}
        onBack={() => {
          forget();
          onValue(null);
        }}
      />
      <MadeSmaller picked={picked} />
      {refused !== null && (
        <p className="look-warnings__one look-panel__told" role="alert">
          <ReasonText reason={refused} />
        </p>
      )}
    </div>
  );
}

/** How many decimals the seconds of `ms` have: a time is said as it is, and not as the nearest one. */
const decimalsOf = (ms: number): number => [1000, 100, 10, 1].findIndex((one) => ms % one === 0);

/** How long something of the drawing takes. */
function TimePart({ part, value, disabled, onValue }: OneProps) {
  const say = useSay();
  const number = useNumbers();
  const id = useId();
  const now = value?.kind === "time" ? value.ms : (part.default ?? 0);
  return (
    <div className="widget-parts__one" role="group" aria-labelledby={`${id}-name`} data-part={part.id}>
      <label id={`${id}-name`} htmlFor={id}>
        {part.label}
      </label>
      <select id={id} className="settings-window__select" value={now} disabled={disabled} onChange={(event) => onValue({ kind: "time", ms: Number(event.target.value) })}>
        {timesOf(part, now).map((ms) => (
          <option key={ms} value={ms}>
            {say.seconds(number(ms / 1000, decimalsOf(ms)))}
          </option>
        ))}
      </select>
      <Back part={part} value={value} disabled={disabled} onBack={() => onValue(null)} />
    </div>
  );
}

const ONE = { colour: ColourPart, image: PicturePart, time: TimePart };

/** The colours first, then the pictures and then the times. */
const KINDS = ["colour", "image", "time"] as const;

/** `parts` as the widget has them, with those of the alarm after the others. */
const byLevel = (parts: Part[]): Part[] => {
  const isOfAlarm = ({ id }: Part) => id.endsWith("_alarm");
  return [...parts.filter((part) => !isOfAlarm(part)), ...parts.filter(isOfAlarm)];
};

/**
 * The colours, the pictures and the times of a look, which are those of every key of the template that has it: those of its
 * drawing, and those of the key under it. What the template does not change is seen as the widget comes, as it is painted.
 */
export function WidgetParts({ card, look, parts, colours, keys, images, readOnly, onPart, onAllBack, onPicture }: WidgetPartsProps) {
  const say = useSay();
  const number = useNumbers();
  const id = useId();
  const section = useRef<HTMLDivElement>(null);
  /** What has the focus in it, and the part it is of. */
  const focused = useRef<{ on: HTMLElement; part: string | undefined } | null>(null);
  // What takes something back goes with it, be it pressed or undone: the focus goes to what it was of.
  useLayoutEffect(() => {
    const { current: had } = focused;
    if (had === null || had.on.isConnected || document.activeElement !== document.body) return;
    const all = section.current;
    const of = had.part === undefined ? null : all?.querySelector(`[data-part="${had.part}"]`);
    (of ?? all)?.querySelector<HTMLElement>(":is(button, select):enabled")?.focus();
  });
  const keep = ({ target }: FocusEvent<HTMLElement>) => {
    focused.current = { on: target, part: target.closest<HTMLElement>("[data-part]")?.dataset.part };
  };
  const isDisabled = readOnly || card.byHand !== undefined;
  const isChanged = look.parts.some((part) => part.id in parts);
  const bad = (colours?.failures ?? []).flatMap(({ part, ratio, required }) => {
    const label = look.parts.find((one) => one.id === part)?.label;
    return label === undefined ? [] : [say.partReadsBadly(label, number(contrastSaid(ratio)), number(required))];
  });
  const isOverImage = Object.values(parts).some(({ kind }) => kind === "image");
  const isAnyColour = Object.values(parts).some(({ kind }) => kind === "colour");
  const said = [...(bad.length === 0 ? [] : [say.readsBadly(bad)]), ...(isOverImage && isAnyColour ? [say.notOverImage] : [])];
  const groups = [
    { name: say.onDrawing, all: look.parts.filter(({ onKey = false }) => !onKey) },
    { name: say.onKey, all: look.parts.filter(({ onKey = false }) => onKey) },
  ];
  return (
    <div ref={section} className="widget-parts" role="group" aria-labelledby={id} onFocus={keep} onBlur={() => (focused.current = null)}>
      <p className="widget-parts__top">
        <span id={id} className="widget-parts__name">
          {say.lookHere(look.label)}
        </span>{" "}
        <span className="editor__hint widget-parts__keys">{say.changesKeys(keys)}</span>
      </p>
      {card.byHand !== undefined && (
        <p className="look-warnings__one look-panel__told">
          <ReasonText reason={card.byHand} />
        </p>
      )}
      {groups
        .filter(({ all }) => all.length > 0)
        .map(({ name, all }, at) => (
          <div key={name} className="widget-parts__group" role="group" aria-labelledby={`${id}-${at}`}>
            <span id={`${id}-${at}`} className="widget-parts__of">
              {name}
            </span>
            {KINDS.map((kind) => byLevel(all.filter((part) => part.kind === kind))).map(
              (all, kind) =>
                all.length > 0 && (
                  <div key={KINDS[kind]} className="widget-parts__all" data-kind={KINDS[kind]}>
                    {all.map((part) => {
                      const One = ONE[part.kind];
                      return (
                        <One
                          key={part.id}
                          part={part}
                          value={parts[part.id]}
                          painted={colours?.colours[part.id]}
                          join={`look:${card.id}/${look.id}/${part.id}`}
                          images={images}
                          disabled={isDisabled}
                          onValue={(value, join) => onPart(part.id, value, join)}
                          onPicture={onPicture}
                        />
                      );
                    })}
                  </div>
                ),
            )}
          </div>
        ))}
      {/* There before it says anything: a screen reader only reads what comes into it. */}
      <div className="look-warnings" role="status">
        {said.join(" ")}
      </div>
      {isChanged && (
        <button type="button" className="widget-parts__all-back" disabled={isDisabled} onClick={onAllBack}>
          {say.backToBuiltIn}
        </button>
      )}
    </div>
  );
}
