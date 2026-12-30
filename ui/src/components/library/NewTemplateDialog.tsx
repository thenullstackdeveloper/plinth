import { type FormEvent, type KeyboardEvent, useId, useLayoutEffect, useRef, useState } from "react";

import type { Created, TemplateList } from "../../adapters/panelApi";
import { useTexts } from "../../texts";
import { TemplateGroups } from "../TemplatePicker";
import { WithNames } from "../WithNames";
import { MAX_TITLE } from "./TemplateRow";

export interface NewTemplateDialogProps {
  /** Those it can be made from: of these, the ones that load and fit. */
  templates: Pick<TemplateList, "builtin" | "user">;
  /** Asks for one with this title, for this game, empty if none was written, made from this template or, with null, blank. */
  onCreate: (title: string, game: string, from: string | null) => void;
  /** The user goes on without making one: the button, or Escape. */
  onClose: () => void;
  /** Whether something else is still being done: until it ends, none is made. */
  busy?: boolean;
}

/** From the last thing of a dialog the focus would leave the page, and from the first too: it goes round. */
export function goRound(event: KeyboardEvent<HTMLDialogElement>) {
  if (event.key !== "Tab") return;
  const all = [...event.currentTarget.querySelectorAll<HTMLElement>("input, select, button:enabled")];
  const [end, other] = event.shiftKey ? [all.at(0), all.at(-1)] : [all.at(-1), all.at(0)];
  if (document.activeElement !== end) return;
  event.preventDefault();
  other?.focus();
}

/** What a new template is called, what it is for and what it starts from. Nothing else can be used meanwhile. */
export function NewTemplateDialog({ templates, onCreate, onClose, busy = false }: NewTemplateDialogProps) {
  const { library: texts } = useTexts();
  const id = useId();
  const dialog = useRef<HTMLDialogElement>(null);
  const field = useRef<HTMLInputElement>(null);
  const [title, setTitle] = useState("");
  const [game, setGame] = useState("");
  const [from, setFrom] = useState("");
  // Closed while it is still in the page, it gives the focus back to what had it.
  useLayoutEffect(() => {
    const open = dialog.current;
    open?.showModal();
    field.current?.focus();
    return () => open?.close();
  }, []);
  // The list is read again while it is open: one that is gone from it is not chosen any more.
  const [builtin, user] = [templates.builtin, templates.user].map((all) => all.filter(({ problem }) => problem === null));
  const chosen = [...builtin, ...user].some(({ key }) => key === from) ? from : "";
  const asked = title.trim();
  const isTooLong = [...asked].length > MAX_TITLE;
  const canCreate = asked !== "" && !isTooLong && !busy;
  const send = (event: FormEvent) => {
    event.preventDefault();
    if (canCreate) onCreate(asked, game.trim(), chosen === "" ? null : chosen);
  };
  return (
    <dialog
      ref={dialog}
      className="unsaved-dialog new-template"
      aria-labelledby={`${id}-name`}
      onKeyDown={goRound}
      onCancel={(event) => {
        event.preventDefault();
        onClose();
      }}
    >
      <form className="new-template__fields" onSubmit={send}>
        <p id={`${id}-name`} className="unsaved-dialog__title">
          {texts.newOne}
        </p>
        <div className="template-row__field">
          <label htmlFor={`${id}-title`}>{texts.titleField}</label>
          <input
            ref={field}
            id={`${id}-title`}
            type="text"
            className="editor__name"
            value={title}
            aria-invalid={isTooLong}
            aria-describedby={isTooLong ? `${id}-long` : undefined}
            onChange={(event) => setTitle(event.target.value)}
          />
          {isTooLong && (
            <p id={`${id}-long`} className="settings-window__hints" role="status">
              {texts.titleTooLong}
            </p>
          )}
        </div>
        <div className="template-row__field">
          <label htmlFor={`${id}-game`}>{texts.gameField}</label>
          <input
            id={`${id}-game`}
            type="text"
            className="editor__name"
            value={game}
            onChange={(event) => setGame(event.target.value)}
          />
        </div>
        <div className="template-row__field">
          <label htmlFor={`${id}-from`}>{texts.startFrom}</label>
          <select
            id={`${id}-from`}
            className="settings-window__select"
            aria-describedby={`${id}-blank`}
            value={chosen}
            onChange={(event) => setFrom(event.target.value)}
          >
            <option value="">{texts.blank}</option>
            <TemplateGroups builtin={builtin} user={user} />
          </select>
          <p id={`${id}-blank`} className="settings-window__hints">
            {texts.blankHas}
          </p>
        </div>
        <div className="settings-window__buttons">
          <button type="button" className="settings-window__button" onClick={onClose}>
            {texts.cancel}
          </button>
          <button type="submit" className="settings-window__button editor__save" disabled={!canCreate}>
            {texts.create}
          </button>
        </div>
      </form>
    </dialog>
  );
}

/**
 * What there is to know of a template that was `asked` for with that title and has been made: that it is not on
 * the panel and why, or that it has another title. Nothing when all is as it was asked.
 */
export function CreatedNote({ created, asked }: { created: Created; asked: string }) {
  const { library: texts } = useTexts();
  const { title, put } = created;
  const lines = [
    title !== asked && texts.madeAs(asked, title),
    put === "locked" && texts.madeLocked(title),
    put === "refused" && texts.madeNotPut(title),
  ].filter((line) => line !== false);
  return lines.length === 0 ? null : <WithNames text={lines.join(" ")} />;
}
