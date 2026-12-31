import { useState } from "react";

import { actionSummary } from "../../actionSummary";
import type { EditAction, EditButton, EditTemplate } from "../../adapters/panelApi";
import { shownFace } from "../../buttonStates";
import { anotherTarget, type Gesture, missingTarget, whyNot } from "../../editorRules";
import { useSay } from "../../keyNames";
import { isIdOfOurs } from "../../store/editorStore";
import { WithNames } from "../WithNames";

export interface CopyPasteProps {
  template: EditTemplate;
  button: EditButton;
  gesture: Gesture;
  /** The state of the button that is chosen, or null for the button itself. */
  face?: number | null;
  /** The button in the text the draft is made of, whose states may come back with another tap. */
  before?: EditButton;
  /** What was copied last, null for nothing yet. */
  copied: EditAction | null;
  /** What each page and folder it leads to is called in the template it comes from, by the action that goes there; null for one of this template. */
  places?: Record<string, string | null> | null;
  disabled?: boolean;
  onCopy: (action: EditAction) => void;
  onPaste: (action: EditAction) => void;
  /** Goes back to what the button does: only in a state that does something else. */
  onBack?: () => void;
}

/** Takes what a gesture does to another one, of any button and any template. What is pasted is on its own. */
export function CopyPaste({
  template,
  button,
  gesture,
  face = null,
  before,
  copied,
  places = null,
  disabled,
  onCopy,
  onPaste,
  onBack,
}: CopyPasteProps) {
  const say = useSay();
  const action = shownFace(button, face)[gesture];
  /** The button as it was when it was copied: another one, or a change, and it is no longer said. */
  const [from, setFrom] = useState<EditButton | null>(null);
  const reason = () => {
    if (copied === null) return null;
    const why = whyNot(button, gesture, copied, face, before);
    if (why !== null) return say[why];
    const missing = missingTarget(copied, template);
    if (missing !== null) return isIdOfOurs(missing) ? say.folderNotHere : say.notInTemplate(missing);
    const another = places === null ? null : anotherTarget(copied, template, places);
    if (another === null) return null;
    return another === "page" ? say.pageNotHere : say.folderNotHere;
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
      {onBack !== undefined && (
        <button type="button" className="settings-window__button" disabled={disabled} onClick={onBack}>
          {say.backToItsKeys}
        </button>
      )}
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
