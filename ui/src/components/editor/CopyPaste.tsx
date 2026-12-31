import { useState } from "react";

import { actionSummary } from "../../actionSummary";
import type { EditAction, EditButton, EditTemplate } from "../../adapters/panelApi";
import { type Gesture, missingTarget, whyNot } from "../../editorRules";
import { useSay } from "../../keyNames";
import { isIdOfOurs } from "../../store/editorStore";
import { WithNames } from "../WithNames";

export interface CopyPasteProps {
  template: EditTemplate;
  button: EditButton;
  gesture: Gesture;
  /** What was copied last, null for nothing yet. */
  copied: EditAction | null;
  disabled?: boolean;
  onCopy: (action: EditAction) => void;
  onPaste: (action: EditAction) => void;
}

/** Takes what a gesture does to another one, of any button and any template. What is pasted is on its own. */
export function CopyPaste({ template, button, gesture, copied, disabled, onCopy, onPaste }: CopyPasteProps) {
  const say = useSay();
  const action = button[gesture];
  /** The button as it was when it was copied: another one, or a change, and it is no longer said. */
  const [from, setFrom] = useState<EditButton | null>(null);
  const reason = () => {
    if (copied === null) return null;
    const why = whyNot(button, gesture, copied);
    if (why !== null) return say[why];
    const missing = missingTarget(copied, template);
    if (missing === null) return null;
    return isIdOfOurs(missing) ? say.folderNotHere : say.notInTemplate(missing);
  };
  const why = reason();
  const canPaste = copied !== null && why === null;
  const isJustCopied = from === button && copied !== null;
  return (
    <div className="editor__copy">
      <button
        type="button"
        className="settings-window__button"
        disabled={action === null}
        onClick={() => {
          if (action === null) return;
          onCopy(action);
          setFrom(button);
        }}
      >
        {say.copy}
      </button>
      <button
        type="button"
        className="settings-window__button"
        disabled={disabled}
        aria-disabled={canPaste ? undefined : true}
        title={copied === null ? say.nothingCopied : undefined}
        onClick={() => canPaste && onPaste(copied)}
      >
        {say.paste}
      </button>
      {/* There before it says anything: a screen reader only reads what comes into it. */}
      <span role="status">{isJustCopied && say.copied(actionSummary(copied, template, say))}</span>
      {!isJustCopied && why !== null && (
        <span className="editor__paste-why">
          <WithNames text={why} />
        </span>
      )}
    </div>
  );
}
