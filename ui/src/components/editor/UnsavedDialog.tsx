import { type ReactNode, useId, useLayoutEffect, useRef } from "react";

import { nameOfTemplate, useEditorStore } from "../../store/editorStore";
import { useTexts } from "../../texts";

export interface UnsavedDialogProps {
  /** The template with changes, as people call it. */
  name: string;
  /** Whether they can be saved: not with something wrong in them. */
  canSave: boolean;
  /** Whether they can be let go: not while they are being saved. */
  canDiscard?: boolean;
  onSave: () => void;
  onDiscard: () => void;
  /** The user goes on where they were: the button, or Escape. */
  onStay: () => void;
}

export interface QuestionProps {
  className: string;
  title: ReactNode;
  /** Escape. */
  onCancel: () => void;
  children: ReactNode;
}

/** A question over the settings, with the buttons that answer it. Nothing else can be used meanwhile. */
export function Question({ className, title: text, onCancel, children }: QuestionProps) {
  const dialog = useRef<HTMLDialogElement>(null);
  const title = useId();
  // Closed while it is still in the page, it gives the focus back to what had it.
  useLayoutEffect(() => {
    const open = dialog.current;
    open?.showModal();
    return () => open?.close();
  }, []);
  return (
    <dialog
      ref={dialog}
      className={className}
      aria-labelledby={title}
      onKeyDown={(event) => {
        if (event.key !== "Tab") return;
        // From the last button the focus would leave the page: it goes round.
        const buttons = [...event.currentTarget.querySelectorAll<HTMLElement>('button:enabled, [tabindex="0"]')];
        const at = buttons.indexOf(document.activeElement as HTMLElement);
        const next = at + (event.shiftKey ? -1 : 1);
        event.preventDefault();
        buttons.at(next === buttons.length ? 0 : next)?.focus();
      }}
      onCancel={(event) => {
        event.preventDefault();
        onCancel();
      }}
    >
      <p id={title} className="unsaved-dialog__title">
        {text}
      </p>
      {children}
    </dialog>
  );
}

/** What to do with the changes that are not saved, before what would lose them. */
export function UnsavedDialog({ name, canSave, canDiscard = true, onSave, onDiscard, onStay }: UnsavedDialogProps) {
  const { editor: say } = useTexts();
  return (
    <Question className="unsaved-dialog" title={say.unsavedIn(name)} onCancel={onStay}>
      <div className="settings-window__buttons">
        <button type="button" className="settings-window__button editor__save" disabled={!canSave} onClick={onSave}>
          {say.save}
        </button>
        <button type="button" className="settings-window__button" disabled={!canDiscard} onClick={onDiscard}>
          {say.discard}
        </button>
        <button type="button" className="settings-window__button" onClick={onStay}>
          {say.stay}
        </button>
      </div>
    </Question>
  );
}

/** The dialog over the settings, while something waits for what the user does with their changes. */
export function UnsavedQuestion() {
  const { asking, askingFolder, editor, problem, saving, answer } = useEditorStore();
  // One question at a time: whether it can be a folder is part of saving it.
  if (!asking || askingFolder !== null || editor === null) return null;
  return (
    <UnsavedDialog
      name={nameOfTemplate(editor.label)}
      canSave={problem === null && !saving}
      canDiscard={!saving}
      onSave={() => void answer("save")}
      onDiscard={() => void answer("discard")}
      onStay={() => void answer("stay")}
    />
  );
}
