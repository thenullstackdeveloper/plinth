import { type ReactNode, useEffect, useRef } from "react";

import { stateCalled } from "../../buttonStates";
import { useSay } from "../../keyNames";
import { asSeen, isElsewhere, nameOfTemplate, useEditorStore } from "../../store/editorStore";
import { useTexts } from "../../texts";
import { ReasonText } from "../ReasonText";
import { WithNames } from "../WithNames";
import { calledAs } from "./EditorPanel";

/**
 * The foot of the buttons: what is undone and done again, what there is to save and where it goes, or why it
 * cannot be, and the buttons that leave it or save it. If the file is another one now, what to do with the
 * draft is asked here.
 */
export function SaveBar() {
  const { editor: say } = useTexts();
  const labelled = useSay();
  const store = useEditorStore();
  const { editor, template, error, problem, justSaved, changedOutside, saving, dirty, onPanel, isPanelOff } = store;
  const foot = useRef<HTMLDivElement>(null);
  /** The button of the foot that has the focus, or had it until it could not be pressed any more. */
  const used = useRef<HTMLElement | null>(null);
  // What was pressed may have nothing more to do: the focus goes to the next one that has, and is not lost.
  useEffect(() => {
    if (!(used.current instanceof HTMLButtonElement) || !used.current.disabled) return;
    used.current = null;
    foot.current?.querySelector<HTMLButtonElement>("button:not(:disabled)")?.focus();
  });
  if (editor === null || template === null) return null;
  const { own, copyName, readOnly } = editor;
  const faulty = template.buttons.find(({ id }) => id === problem?.button);
  /** The state of it that is wrong: what Rust says has only its number. */
  const state = faulty === undefined ? null : stateCalled(faulty, problem?.face ?? null, labelled);

  const line = (): ReactNode => {
    if (error !== null) return <ReasonText reason={error} />;
    if (readOnly !== null) return <ReasonText reason={readOnly} />;
    if (problem !== null) {
      return (
        <>
          {faulty !== undefined && `${calledAs(faulty, labelled)}${state === null ? "" : ` (${state})`}: `}
          <ReasonText reason={asSeen(template, problem, say.folderWithoutName)} />
        </>
      );
    }
    const goesTo = isPanelOff ? say.goesToCopyReady : say.goesToCopy;
    if (dirty) return <WithNames text={own ? say.unsaved : goesTo(copyName ?? "")} />;
    if (justSaved === null) return own ? say.allSaved : say.fromPlinth;
    const { name, copy, folder, away, notShown, still, left = null, unchosen = null } = justSaved;
    const kept = () => {
      if (notShown !== null) {
        return (
          <>
            <WithNames text={say.savedNotShown(name)} /> <ReasonText reason={notShown} />
          </>
        );
      }
      if (folder != null) return <WithNames text={say.savedFolder(folder)} />;
      if (away) return <WithNames text={say.savedAway(name)} />;
      if (isPanelOff) return <WithNames text={copy ? say.savedCopyReady(name) : say.savedReady} />;
      return <WithNames text={copy ? say.savedCopy(name) : say.saved} />;
    };
    return (
      <>
        {kept()}
        {still !== null && (
          <>
            {" "}
            {still.applications.length > 0 && `${say.still(still.applications.join(", "))} `}
            {/* Nobody knows which they are, and the file was not taken away. */}
            {still.applications.length === 0 && folder && left === null && unchosen === null && `${say.fileStays} `}
            <ReasonText reason={still.reason} />
          </>
        )}
        {left !== null && (
          <>
            {" "}
            {say.fileStays} <ReasonText reason={left} />
          </>
        )}
        {unchosen !== null && (
          <>
            {" "}
            {say.notNoted} <ReasonText reason={unchosen} />
          </>
        )}
      </>
    );
  };
  const isAlert = error !== null || problem !== null || [justSaved?.still, justSaved?.notShown, justSaved?.left, justSaved?.unchosen].some((one) => (one ?? null) !== null);
  const isAway = dirty && isElsewhere(store);
  const elsewhere = isPanelOff ? say.elsewhereReady : say.elsewhere;
  return (
    <div
      ref={foot}
      className="editor__foot"
      data-asks={changedOutside || undefined}
      onFocus={(event) => {
        used.current = event.target as HTMLElement;
      }}
      onBlur={(event) => {
        if (event.relatedTarget !== null) used.current = null;
      }}
    >
      <button type="button" className="settings-window__button" disabled={!store.canUndo} onClick={store.undo}>
        {say.undo}
      </button>
      <button type="button" className="settings-window__button" disabled={!store.canRedo} onClick={store.redo}>
        {say.redo}
      </button>
      <div className="editor__lines">
        {isAway && onPanel !== null && (
          <p className="editor__other">
            <WithNames text={elsewhere(nameOfTemplate(editor.label), nameOfTemplate(onPanel.label))} />
          </p>
        )}
        {store.notPut !== null && (
          <p className="editor__not-put" role="alert">
            {"name" in store.notPut ? <WithNames text={say.notPut(store.notPut.name)} /> : <ReasonText reason={store.notPut} />}
          </p>
        )}
        <p className="editor__status" role={isAlert ? "alert" : "status"}>
          {line()}
        </p>
      </div>
      {changedOutside && (
        <>
          <button type="button" className="settings-window__button" onClick={() => void store.readAgain()}>
            {say.readAgain}
          </button>
          <button
            type="button"
            className="settings-window__button"
            disabled={saving}
            onClick={() => void store.save(true)}
          >
            {say.saveInCopy}
          </button>
        </>
      )}
      {dirty && !changedOutside && (
        <button type="button" className="settings-window__button" disabled={saving} onClick={store.discard}>
          {say.discard}
        </button>
      )}
      <button
        type="button"
        className="settings-window__button editor__save"
        disabled={!dirty || saving || problem !== null || readOnly !== null || changedOutside}
        onClick={() => void store.save()}
      >
        {say.save}
      </button>
    </div>
  );
}
