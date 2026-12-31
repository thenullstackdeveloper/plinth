import { useId, useLayoutEffect, useRef } from "react";

import type { TemplateChoice, TemplateList } from "../../adapters/panelApi";
import { nameOfTemplate } from "../../store/editorStore";
import { useTexts } from "../../texts";
import { WithNames } from "../WithNames";
import { goRound } from "./NewTemplateDialog";

export interface DeleteDialogProps {
  template: TemplateChoice;
  /** Whether it is the one on the panel. */
  onPanel: boolean;
  /** Whether the panel is off this computer. */
  panelOff?: boolean;
  /** Whether it is the one the user chose, while the panel has another one. */
  isChoice: boolean;
  /** Whether it has changes in the buttons that are not saved. */
  hasChanges: boolean;
  /** Whether it cannot go to the Recycle Bin: what is asked is whether to delete it for good. */
  noBin: boolean;
  onDelete: () => void;
  /** The user goes on without deleting it: the button, or Escape. */
  onClose: () => void;
  /** What the panel changes to, as people call it, if it is `onPanel` and that is known. */
  next?: string | null;
  /** Whether something is being done: this one, and there is no going back, or `other`, which it waits for. */
  busy?: "this" | "other" | null;
}

/** Whether to delete a template of the user's, and what goes with it. Nothing else can be used meanwhile. */
export function DeleteDialog(props: DeleteDialogProps) {
  const { template, onPanel, panelOff = false, isChoice, hasChanges, noBin, onDelete, onClose, next = null, busy = null } = props;
  const { library: texts } = useTexts();
  const id = useId();
  const dialog = useRef<HTMLDialogElement>(null);
  const cancel = useRef<HTMLButtonElement>(null);
  // Closed while it is still in the page, it gives the focus back to what had it.
  useLayoutEffect(() => {
    const open = dialog.current;
    open?.showModal();
    return () => open?.close();
  }, []);
  const isDeleting = busy === "this";
  // Enter, pressed without reading, deletes nothing; nor does it with the second question.
  useLayoutEffect(() => {
    (isDeleting ? dialog : cancel).current?.focus();
  }, [isDeleting, noBin]);
  const { applications } = template;
  const isUsed = applications.length > 0;
  const changesTo = panelOff ? texts.deleteReady : texts.deleteShown;
  const lines = [
    noBin && texts.noBin,
    onPanel && (next === null ? texts.deleteShownOther : changesTo(next)),
    isChoice && (panelOff ? texts.deleteChosenReady : texts.deleteChosen),
    isUsed && texts.deleteUsed(applications),
    hasChanges && texts.deleteChanges,
    !noBin && (isUsed ? texts.toBinUsed : texts.toBin),
  ].filter((line) => line !== false);
  return (
    <dialog
      ref={dialog}
      tabIndex={-1}
      className="unsaved-dialog delete-template"
      aria-labelledby={`${id}-name`}
      aria-describedby={`${id}-what`}
      aria-busy={isDeleting}
      onKeyDown={(event) => {
        if (!isDeleting) return goRound(event);
        // It is too late to leave, and there is nowhere to go: it says what came of it.
        if (["Escape", "Tab"].includes(event.key)) event.preventDefault();
      }}
      onCancel={(event) => {
        event.preventDefault();
        if (!isDeleting) onClose();
      }}
    >
      <p id={`${id}-name`} className="unsaved-dialog__title">
        <WithNames text={texts.deleteAsk(nameOfTemplate(template.label))} />
      </p>
      <ul id={`${id}-what`} className="delete-template__what">
        {lines.map((line) => (
          <li key={line}>
            <WithNames text={line} />
          </li>
        ))}
      </ul>
      <div className="settings-window__buttons">
        <button ref={cancel} type="button" className="settings-window__button" disabled={isDeleting} onClick={onClose}>
          {texts.cancel}
        </button>
        <button
          type="button"
          className="settings-window__button delete-template__yes"
          disabled={busy !== null}
          onClick={({ detail }) => {
            // The second click of two in a row was for the question before this one.
            if (!noBin || detail < 2) onDelete();
          }}
        >
          {noBin ? texts.deleteForGood : texts.delete}
        </button>
      </div>
    </dialog>
  );
}

/**
 * What the panel changes to if the template on it, `key`, goes, as Rust decides it: the one of the application
 * in use, for one put there by hand, the one the user chose or `Night Shift`; each only if it loads and fits. Null
 * when the list does not say it, with two applications called the same. Off this computer the panel follows
 * no application.
 */
export function nextOnPanel(key: string, { app, panelOff, waiting, builtin, user, embedded }: TemplateList): string | null {
  const ofApp = [...user, ...builtin].filter(({ applications }) => app !== null && !panelOff && applications.includes(app));
  if (ofApp.length > 1) return null;
  const all = [...user, ...builtin].filter((one) => one.key !== key);
  const own = ofApp.filter((one) => one.key !== key);
  const chosen = all.find((one) => one.key === waiting?.key);
  const desktop = all.find((one) => one.key === "builtin:desktop/");
  return [...own, chosen, desktop].find((one) => one?.problem === null)?.label ?? embedded;
}
