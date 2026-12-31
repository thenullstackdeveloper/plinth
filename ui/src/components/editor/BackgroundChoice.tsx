import { useId, useRef } from "react";

import type { EditorImage, Picked, Picture, Reason } from "../../adapters/panelApi";
import { drawingOfPicked, newPicture, pictureKey, pictureName } from "../../look";
import { useTexts } from "../../texts";
import { ReasonText } from "../ReasonText";
import { ButtonIcon } from "./ButtonIcon";
import { Choices } from "./Choices";
import { MadeSmaller, usePick, usePicked } from "./PictureField";

export interface BackgroundChoiceProps {
  /** The drawing of the picture there is. */
  image: EditorImage | undefined;
  /** What the picture is called, or null without any. */
  name: string | null;
  /** Where it goes, for one of the whole template. */
  where?: "panel" | "pages";
  /** It is to go somewhere else. Without it, where it goes is only said. */
  onWhere?: (where: "panel" | "pages") => void;
  onPick: () => void;
  onRemove: () => void;
  disabled?: boolean;
}

/** The picture behind the panel, behind its pages or behind one of them, to choose it, take it away or say where it goes. */
export function BackgroundChoice({ image, name, where, onWhere, onPick, onRemove, disabled }: BackgroundChoiceProps) {
  const { editor: say } = useTexts();
  const id = useId();
  const pick = useRef<HTMLButtonElement>(null);
  const places = { panel: say.behindPanel, pages: say.behindPages };
  return (
    <div className="background-choice" role="group" aria-labelledby={id}>
      <div className="background-choice__top">
        <b id={id}>{say.background}</b>
        {where !== undefined && onWhere === undefined && <span className="editor__hint">{places[where]}</span>}
      </div>
      <div className="background-choice__row">
        {name === null ? (
          <span className="editor__hint background-choice__name">{where === undefined ? say.likeTheTemplate : say.noImage}</span>
        ) : (
          <>
            <span className="background-choice__tile">
              <ButtonIcon image={image} />
            </span>
            <span className="background-choice__name" title={name}>
              {name}
            </span>
          </>
        )}
        <button ref={pick} type="button" className="settings-window__button" disabled={disabled} onClick={onPick}>
          {name === null ? say.chooseImage : say.changeIt}
        </button>
        {name !== null && (
          <button
            type="button"
            className="settings-window__button"
            disabled={disabled}
            onClick={() => {
              // It goes with the picture, and the focus would be nowhere.
              pick.current?.focus();
              onRemove();
            }}
          >
            {say.remove}
          </button>
        )}
      </div>
      {where !== undefined && onWhere !== undefined && (
        <Choices
          name={say.whereItGoes}
          options={(["panel", "pages"] as const).map((value) => ({ value, name: places[value] }))}
          chosen={where}
          disabled={disabled}
          onChoose={onWhere}
        />
      )}
    </div>
  );
}

export interface BackgroundRowProps extends Pick<BackgroundChoiceProps, "where" | "onWhere" | "onPick" | "onRemove"> {
  /** The picture there is. */
  picture: Picture | null;
  /** The images there are, by their `pictureKey`. */
  images: Record<string, EditorImage>;
  /** Whether it is only to be read. */
  readOnly: boolean;
  /** What the picture was as it was chosen, if it was a moment ago. */
  picked: Picked | null;
  /** Why the last one asked for was not put. */
  refused: Reason | null;
}

/** `BackgroundChoice` for the picture of a draft, with what was done with the one chosen, or why it was not put. */
export function BackgroundRow({ picture, images, readOnly, picked, refused, ...choice }: BackgroundRowProps) {
  return (
    <>
      <BackgroundChoice
        {...choice}
        image={picture === null ? undefined : images[pictureKey(picture)]}
        name={picture === null ? null : pictureName(picture)}
        disabled={readOnly}
      />
      <MadeSmaller picked={picked} />
      {refused !== null && (
        <p className="look-warnings__one look-panel__told" role="alert">
          <ReasonText reason={refused} />
        </p>
      )}
    </>
  );
}

export interface BackgroundFieldProps extends Pick<BackgroundRowProps, "picture" | "images" | "readOnly"> {
  /** Another picture, or none. */
  onBackground: (picture: Picture | null) => void;
  /** The drawing of a picture that was just chosen, by its `pictureKey`. */
  onPicture: (key: string, image: EditorImage) => void;
}

/** The picture behind a page, where there is only that one: it asks for the file, and says what was done with it. */
export function BackgroundField({ onBackground, onPicture, ...row }: BackgroundFieldProps) {
  const { picture } = row;
  const [picked, setPicked] = usePicked(picture);
  const { pick, refused, forget } = usePick("background", (picked) => {
    const picture = newPicture(picked);
    setPicked(picked);
    onPicture(pictureKey(picture), drawingOfPicked(picked));
    onBackground(picture);
  });
  return (
    <BackgroundRow
      {...row}
      picked={picked}
      refused={refused}
      onPick={() => void pick()}
      onRemove={() => {
        forget();
        onBackground(null);
      }}
    />
  );
}
