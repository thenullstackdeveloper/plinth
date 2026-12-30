import type { ReactNode } from "react";

import { isDirty, useEditorStore } from "../../store/editorStore";
import { useTexts } from "../../texts";
import { ReasonText } from "../ReasonText";

/**
 * The foot of the buttons: what there is to save and where it goes, or why it was not, and the button that
 * saves it. If the file is another one now, what to do with the draft is asked here.
 */
export function SaveBar() {
  const { editor: say } = useTexts();
  const state = useEditorStore();
  const { editor, error, justSaved, changedOutside, saving, save, readAgain } = state;
  if (editor === null) return null;
  const dirty = isDirty(state);
  const { own, copyName, readOnly } = editor;

  const line = (): ReactNode => {
    if (error !== null) return <ReasonText reason={error} />;
    if (readOnly !== null) return <ReasonText reason={readOnly} />;
    if (dirty) return own ? say.unsaved : say.goesToCopy(copyName ?? "");
    if (justSaved === null) return own ? say.allSaved : say.fromPlinth;
    const { copy, notShown, still } = justSaved;
    const kept = copy ? say.savedCopy(editor.label.replace(/\/$/, "")) : say.saved;
    return (
      <>
        {notShown === null ? kept : <ReasonText reason={notShown} />}
        {still !== null && (
          <>
            {" "}
            {still.applications.length > 0 && `${say.still(still.applications.join(", "))} `}
            <ReasonText reason={still.reason} />
          </>
        )}
      </>
    );
  };
  const isAlert = error !== null || (justSaved !== null && (justSaved.still !== null || justSaved.notShown !== null));
  return (
    <div className="editor__foot">
      <p className="editor__status" role={isAlert ? "alert" : "status"}>
        {line()}
      </p>
      {changedOutside && (
        <>
          <button type="button" className="settings-window__button" onClick={() => void readAgain()}>
            {say.readAgain}
          </button>
          <button type="button" className="settings-window__button" disabled={saving} onClick={() => void save(true)}>
            {say.saveInCopy}
          </button>
        </>
      )}
      <button
        type="button"
        className="settings-window__button editor__save"
        disabled={!dirty || saving || readOnly !== null || changedOutside}
        onClick={() => void save()}
      >
        {say.save}
      </button>
    </div>
  );
}
