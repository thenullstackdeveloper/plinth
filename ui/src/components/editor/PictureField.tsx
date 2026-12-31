import { useEffect, useId, useLayoutEffect, useRef, useState } from "react";

import { type EditorImage, type Picked, pickPicture, type Picture, type Reason, reasonOf } from "../../adapters/panelApi";
import { useSay } from "../../keyNames";
import { drawingOfPicked, newPicture, pictureKey, pictureName } from "../../look";
import { useEditorStore } from "../../store/editorStore";
import { useWeight } from "../../texts";
import { ReasonText } from "../ReasonText";
import { ButtonIcon } from "./ButtonIcon";
import { Sign } from "./Signs";

/**
 * Asks for a picture of the user for `use`, one time at once, and gives the one chosen to `onPicked`. `refused` is why the
 * last one was not put, until another is asked for. Once what it was for is not in sight, or not there (`isThere`), it is
 * not put, and that is said at the foot.
 */
export function usePick(use: "icon" | "image" | "background", onPicked: (picked: Picked) => void, isThere: () => boolean = () => true) {
  const [refused, setRefused] = useState<Reason | null>(null);
  const isAsking = useRef(false);
  // Making a large one smaller takes a moment, and the button may be another one by then: what is done with it is
  // of the button as it is now, and nothing once it is not in sight.
  const latest = useRef<{ onPicked: typeof onPicked; isThere: typeof isThere } | null>({ onPicked, isThere });
  useEffect(() => {
    latest.current = { onPicked, isThere };
    return () => {
      latest.current = null;
    };
  });
  const pick = async () => {
    if (isAsking.current) return;
    isAsking.current = true;
    const { sayNotPut } = useEditorStore.getState();
    sayNotPut(null);
    setRefused(null);
    const now = () => (latest.current?.isThere() === true ? latest.current : null);
    try {
      const picked = await pickPicture(use);
      if (picked === null) return;
      const there = now();
      if (there === null) sayNotPut({ name: picked.name });
      else there.onPicked(picked);
    } catch (e) {
      if (now() === null) sayNotPut(reasonOf(e));
      else setRefused(reasonOf(e));
    } finally {
      isAsking.current = false;
    }
  };
  return { pick, refused, forget: () => setRefused(null) };
}

/**
 * What was said of the last picture chosen for each of `pictures`, those there are, and how to add another one. It goes
 * with its picture: once that is in none of them, it does not come back.
 */
export function usePickedAmong(pictures: (Picture | null)[]) {
  const [all, setAll] = useState<Picked[]>([]);
  const keyOf = ({ id }: Picked) => `new:${id}`;
  const keys = pictures.map((picture) => picture && pictureKey(picture));
  const before = useRef(keys);
  useLayoutEffect(() => {
    const isGone = (key: string) => before.current.includes(key) && !keys.includes(key);
    if (all.some((one) => isGone(keyOf(one)))) setAll(all.filter((one) => !isGone(keyOf(one))));
    before.current = keys;
  }, [JSON.stringify(keys)]);
  return {
    last: all.at(-1) ?? null,
    of: (picture: Picture | null) => all.find((one) => picture !== null && keyOf(one) === pictureKey(picture)) ?? null,
    add: (picked: Picked) => setAll((there) => [...there.filter(({ id }) => id !== picked.id), picked]),
  };
}

/** `usePickedAmong` for the only picture there is. */
export function usePicked(picture: Picture | null) {
  const { last, add } = usePickedAmong([picture]);
  return [last, add] as const;
}

/** Says that `picked` was made smaller or lighter, if it was. */
export function MadeSmaller({ picked }: { picked: Picked | null }) {
  const say = useSay();
  const weight = useWeight();
  const size = (width: number, height: number) => `${width} × ${height}`;
  const said = () => {
    if (picked?.was != null) return say.madeSmaller(size(...picked.was), size(picked.width, picked.height));
    if (picked?.weighed == null) return null;
    const [was, is] = picked.weighed;
    return say.madeLighter(weight(was), weight(is, was));
  };
  const text = said();
  if (text === null) return null;
  return (
    <p className="editor__hint look-panel__told" role="status">
      {text}
    </p>
  );
}

export interface PictureShownProps {
  /** The icon or the image there is. */
  picture: Picture | null;
  /** In a state, the one of the button, which is seen without one of its own. */
  ofButton?: Picture | null;
  /** What it says when there is none. */
  none: string;
  /** The images there are, by their `pictureKey`. */
  images: Record<string, EditorImage>;
  /** The colours it is seen in. */
  vars?: Record<string, string>;
}

/** The icon or the image there is: in small, and what it is called beside it, which is whole in its title when it is cut. */
export function PictureShown({ picture, ofButton = null, none, images, vars }: PictureShownProps) {
  const say = useSay();
  const seen = picture ?? ofButton;
  const isOfButton = picture === null && seen !== null;
  const name = seen === null ? none : pictureName(seen);
  return (
    <>
      <span className="look-panel__tile" data-of-button={isOfButton || undefined} style={vars}>
        <ButtonIcon image={seen === null ? undefined : images[pictureKey(seen)]} />
      </span>
      <span className="look-panel__what" data-whole={seen === null || undefined} title={name}>
        {name}
      </span>
      {isOfButton && <span className="look-panel__like">{say.likeTheButton}</span>}
    </>
  );
}

export interface PictureFieldProps {
  /** The image there is. */
  image: Picture | null;
  /** In a state, the one of the button, which is seen without one of its own. */
  ofButton?: Picture | null;
  /** The images there are, by their `pictureKey`. */
  images: Record<string, EditorImage>;
  /** Whether it is only to be read. */
  readOnly: boolean;
  /** Another image, or none. */
  onImage: (image: Picture | null) => void;
  /** The drawing of a picture that was just chosen, by its `pictureKey`. */
  onPicture: (key: string, image: EditorImage) => void;
}

/** The image a button is filled with, to choose one of the user's or to take it away. */
export function PictureField({ image, ofButton, images, readOnly, onImage, onPicture }: PictureFieldProps) {
  const say = useSay();
  const id = useId();
  const choose = useRef<HTMLButtonElement>(null);
  const [picked, setPicked] = usePicked(image);
  const { pick, refused, forget } = usePick("image", (picked) => {
    const picture = newPicture(picked);
    setPicked(picked);
    onPicture(pictureKey(picture), drawingOfPicked(picked));
    onImage(picture);
  });
  const remove = ofButton === undefined ? say.removeImage : say.backToButton;
  return (
    <>
      <div className="look-panel__row look-panel__image" role="group" aria-labelledby={id}>
        <span id={id} className="look-panel__label">
          {say.image}
        </span>
        <PictureShown picture={image} ofButton={ofButton} none={say.noImage} images={images} />
        <button
          ref={choose}
          type="button"
          className="settings-window__button"
          disabled={readOnly}
          onClick={() => void pick()}
        >
          {say.chooseIt}
        </button>
        <button
          type="button"
          className="settings-window__button look-panel__remove"
          aria-label={remove}
          title={remove}
          disabled={readOnly || image === null}
          onClick={() => {
            // With nothing left to take away it is off, and the focus would be nowhere.
            choose.current?.focus();
            forget();
            onImage(null);
          }}
        >
          <Sign name="remove" />
        </button>
      </div>
      <MadeSmaller picked={picked} />
      {refused !== null && (
        <p className="look-warnings__one look-panel__told" role="alert">
          <ReasonText reason={refused} />
        </p>
      )}
    </>
  );
}
