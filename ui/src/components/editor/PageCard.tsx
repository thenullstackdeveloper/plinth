import { useId } from "react";

import type { EditorImage, EditPage, Picture } from "../../adapters/panelApi";
import { MOST_LETTERS } from "../../store/editorStore";
import { useTexts } from "../../texts";
import { BackgroundField } from "./BackgroundChoice";
import { Sign } from "./Signs";

export interface PageCardProps {
  page: EditPage;
  /** Whether it can only be looked at. */
  readOnly: boolean;
  /** Its name was written: nothing for none. */
  onRename: (name: string) => void;
  onRemove: () => void;
  /** The images there are, by their `pictureKey`. */
  images?: Record<string, EditorImage>;
  /** Another picture behind it, or none for that of the template. */
  onBackground?: (picture: Picture | null) => void;
  /** The drawing of a picture that was just chosen, by its `pictureKey`. */
  onPicture?: (key: string, image: EditorImage) => void;
}

/** What there is to change of a page: its name, what is behind it, and taking it away. */
export function PageCard({ page, readOnly, onRename, onRemove, images = {}, onBackground = () => {}, onPicture = () => {} }: PageCardProps) {
  const { editor: say } = useTexts();
  const id = useId();
  return (
    <div className="page-card">
      <label htmlFor={id}>{say.nameOfPage}</label>
      <input
        id={id}
        type="text"
        className="editor__name"
        autoComplete="off"
        spellCheck={false}
        placeholder={say.noPageName}
        value={page.name ?? ""}
        disabled={readOnly}
        // `maxLength` counts a sword as two.
        onChange={(event) => onRename([...event.target.value].slice(0, MOST_LETTERS).join(""))}
      />
      <BackgroundField picture={page.background} images={images} readOnly={readOnly} onBackground={onBackground} onPicture={onPicture} />
      <button type="button" className="settings-window__button page-card__delete" disabled={readOnly} onClick={onRemove}>
        <Sign name="remove" />
        {say.deletePage}
      </button>
    </div>
  );
}
