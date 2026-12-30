import { useEditorStore } from "../../store/editorStore";
import { useTexts } from "../../texts";
import { WithNames } from "../WithNames";
import { Question } from "./UnsavedDialog";

export interface FolderDialogProps {
  /** The name of the folder. */
  name: string;
  onAccept: () => void;
  /** Nothing is saved: the button, or Escape. */
  onCancel: () => void;
}

/** Says that the template will be a folder, called `name`, before it is. Nothing else can be used meanwhile. */
export function FolderDialog({ name, onAccept, onCancel }: FolderDialogProps) {
  const { editor: say } = useTexts();
  return (
    <Question className="folder-dialog" title={<WithNames text={say.becomesFolder(name)} />} onCancel={onCancel}>
      <p className="folder-dialog__why">{say.whyAFolder}</p>
      <div className="settings-window__buttons">
        <button type="button" className="settings-window__button editor__save" onClick={onAccept}>
          {say.save}
        </button>
        <button type="button" className="settings-window__button" onClick={onCancel}>
          {say.cancel}
        </button>
      </div>
    </Question>
  );
}

/** The dialog over the settings, while saving waits for what the user says of the folder. */
export function FolderQuestion() {
  const { askingFolder, answerFolder } = useEditorStore();
  if (askingFolder === null) return null;
  return <FolderDialog name={askingFolder} onAccept={() => answerFolder(true)} onCancel={() => answerFolder(false)} />;
}
