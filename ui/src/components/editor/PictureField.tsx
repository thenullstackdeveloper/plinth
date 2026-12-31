import { useEffect, useId, useLayoutEffect, useRef, useState } from "react";

import { type EditorImage, type Picked, pickPicture, type Picture, type Reason, reasonOf } from "../../adapters/panelApi";
import { useSay } from "../../keyNames";
import { newPicture, pictureKey, pictureName } from "../../look";
import { ReasonText } from "../ReasonText";
import { ButtonIcon } from "./ButtonIcon";
import { Sign } from "./Signs";

/**
 * Asks for a picture of the user for `use`, one time at once, and gives the one chosen to `onPicked`. `refused` is
 * why the last one was not put, until another is asked for.
 */
export function usePick(use: "icon" | "image" | "background", onPicked: (picked: Picked) => void) {
  const [refused, setRefused] = useState<Reason | null>(null);
  const isAsking = useRef(false);
  // Making a large one smaller takes a moment, and the button may be another one by then: what is done with it is
  // of the button as it is now, and nothing once it is not in sight.
  const latest = useRef<typeof onPicked | null>(onPicked);
  useEffect(() => {
    latest.current = onPicked;
    return () => {
      latest.current = null;
    };
  });
  const pick = async () => {
    if (isAsking.current) return;
    isAsking.current = true;
    setRefused(null);
    try {
      const picked = await pickPicture(use);
      if (picked !== null) latest.current?.(picked);
    } catch (e) {
      setRefused(reasonOf(e));
    } finally {
      isAsking.current = false;
    }
  };
  return { pick, refused, forget: () => setRefused(null) };
}

/** The last picture chosen, and how to change it: none once `picture`, the one there is, is not it any more. */
export function usePicked(picture: Picture | null) {
  const [picked, setPicked] = useState<Picked | null>(null);
  const key = picture && pictureKey(picture);
  const before = useRef(key);
  useLayoutEffect(() => {
    if (picked !== null && before.current === `new:${picked.id}` && key !== before.current) setPicked(null);
    before.current = key;
  }, [key]);
  return [picked, setPicked] as const;
}

/** Says that `picked` was made smaller, if it was. */
export function MadeSmaller({ picked }: { picked: Picked | null }) {
  const say = useSay();
  if (picked?.was == null) return null;
  const size = (width: number, height: number) => `${width} × ${height}`;
  return (
    <p className="editor__hint look-panel__told" role="status">
      {say.madeSmaller(size(...picked.was), size(picked.width, picked.height))}
    </p>
  );
}

export interface PictureTileProps {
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

/** The icon or the image there is, in small. There is no room for what it is called: that is read by pointing at it, and by a screen reader. */
export function PictureTile({ picture, ofButton = null, none, images, vars }: PictureTileProps) {
  const say = useSay();
  const seen = picture ?? ofButton;
  const isOfButton = picture === null && seen !== null;
  const name = seen === null ? none : isOfButton ? `${pictureName(seen)} · ${say.likeTheButton}` : pictureName(seen);
  return (
    <span className="look-panel__tile" title={name} data-of-button={isOfButton || undefined} style={vars}>
      <ButtonIcon image={seen === null ? undefined : images[pictureKey(seen)]} />
      <span className="plinth-visually-hidden">{name}</span>
    </span>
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
    onPicture(pictureKey(picture), { uri: picked.uri, mask: false });
    onImage(picture);
  });
  const remove = ofButton === undefined ? say.removeImage : say.backToButton;
  return (
    <>
      <div className="look-panel__row look-panel__image" role="group" aria-labelledby={id}>
        <span id={id} className="look-panel__label">
          {say.image}
        </span>
        <PictureTile picture={image} ofButton={ofButton} none={say.noImage} images={images} />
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
