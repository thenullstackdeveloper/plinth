import { useId } from "react";

import type { EditPage } from "../../adapters/panelApi";
import { useTexts } from "../../texts";
import { Sign } from "./Signs";

export interface PageCardProps {
  page: EditPage;
  /** Whether it can only be looked at. */
  readOnly: boolean;
  /** Its name was written: nothing for none. */
  onRename: (name: string) => void;
  onRemove: () => void;
}

/** The most letters the name of a page has, whatever each of them takes, as Rust counts them. */
const MOST_LETTERS = 24;

/** What there is to change of a page: its name, and taking it away. */
export function PageCard({ page, readOnly, onRename, onRemove }: PageCardProps) {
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
      <button type="button" className="settings-window__button page-card__delete" disabled={readOnly} onClick={onRemove}>
        <Sign name="remove" />
        {say.deletePage}
      </button>
    </div>
  );
}
