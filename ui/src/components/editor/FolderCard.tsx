import { useId } from "react";

import type { AfterPress, EditFolder } from "../../adapters/panelApi";
import { MOST_LETTERS } from "../../store/editorStore";
import { useTexts } from "../../texts";
import { Choices } from "./Choices";
import { Sign } from "./Signs";

export interface FolderCardProps {
  folder: EditFolder;
  /** Whether it can only be looked at. */
  readOnly: boolean;
  /** Its name was written: nothing for none. */
  onRename: (name: string) => void;
  /** Its name is no longer being written. */
  onRenamed?: () => void;
  onAfterPress: (after: AfterPress) => void;
  onRemove: () => void;
}

/** What there is to change of a folder: its name, what it does after one of its buttons, and taking it away. */
export function FolderCard({ folder, readOnly, onRename, onRenamed, onAfterPress, onRemove }: FolderCardProps) {
  const { editor: say } = useTexts();
  const id = useId();
  const does: { value: AfterPress; name: string }[] = [
    { value: "close", name: say.itCloses },
    { value: "home", name: say.goesToStart },
    { value: "stay", name: say.staysOpen },
  ];
  return (
    <div className="page-card">
      <label htmlFor={id}>{say.nameOfFolder}</label>
      <input
        id={id}
        type="text"
        className="editor__name"
        autoComplete="off"
        spellCheck={false}
        aria-describedby={`${id}-hint`}
        value={folder.name ?? ""}
        disabled={readOnly}
        // `maxLength` counts a sword as two.
        onChange={(event) => onRename([...event.target.value].slice(0, MOST_LETTERS).join(""))}
        onBlur={onRenamed}
      />
      <p id={`${id}-hint`} className="editor__hint">
        {say.folderNameIs}
      </p>
      <b>{say.afterItsButtons}</b>
      <Choices name={say.afterItsButtons} options={does} chosen={folder.afterPress} disabled={readOnly} onChoose={onAfterPress} />
      <button type="button" className="settings-window__button page-card__delete" disabled={readOnly} onClick={onRemove}>
        <Sign name="remove" />
        {say.deleteFolder}
      </button>
    </div>
  );
}
