import { type FormEvent, useEffect, useId, useRef, useState } from "react";

import type { TemplateChoice } from "../../adapters/panelApi";
import { useTexts } from "../../texts";
import { Sign } from "../editor/Signs";
import { ReasonText } from "../ReasonText";

/** What a row says of its template, and what it asks for. */
interface TemplateRowProps {
  template: TemplateChoice;
  /** Whether it is one of the user's. */
  own: boolean;
  /** Whether it is the one on the panel. */
  onPanel: boolean;
  /** Whether the panel is off this computer, so nothing is seen on it. */
  panelOff: boolean;
  /** Whether the panel is locked, so no other template goes on it. */
  locked: boolean;
  /** Whether it opens to be given a title, as a copy does once it is made. */
  renaming: boolean;
  onPut: () => void;
  onEdit: () => void;
  onDuplicate: () => void;
  /** Asks whether to delete it, for one of the user's. */
  onDelete: () => void;
  /** Gives it the title and the game; one that is null was not touched. */
  onRename: (title: string | null, game: string | null) => void;
}

/** The longest title, in letters of any alphabet: Rust's `MAX_TITLE_CHARS`. */
export const MAX_TITLE = 40;

interface TitleFieldsProps {
  title: string;
  game: string;
  /** With what was changed, and null for what was not. */
  onDone: (title: string | null, game: string | null) => void;
  onLeave: () => void;
}

/** Where the title and the game of a template are written, the title first. They are sent with Enter; Escape leaves them. */
function TitleFields({ title, game, onDone, onLeave }: TitleFieldsProps) {
  const { library: texts } = useTexts();
  const id = useId();
  const field = useRef<HTMLInputElement>(null);
  const [written, setWritten] = useState({ title, game });
  // It is written over what it has: the name of a copy is only a proposal.
  useEffect(() => {
    field.current?.focus();
    field.current?.select();
    field.current?.closest("li")?.scrollIntoView({ block: "nearest" });
  }, []);
  /** What is written of `was`, or null as long as it says the same. */
  const changed = (now: string, was: string) => (now.trim() === was.trim() ? null : now.trim());
  const newTitle = changed(written.title, title);
  // The name of a folder, which one without a title goes by, can be longer.
  const isTooLong = newTitle !== null && [...newTitle].length > MAX_TITLE;
  const send = (event: FormEvent) => {
    event.preventDefault();
    if (!isTooLong) onDone(newTitle, changed(written.game, game));
  };
  return (
    <form
      className="template-row__fields"
      onSubmit={send}
      onKeyDown={(event) => {
        // Of a text that is still being composed, it only takes that back.
        if (event.key === "Escape" && !event.nativeEvent.isComposing) onLeave();
      }}
    >
      <div className="template-row__field">
        <label htmlFor={`${id}-title`}>{texts.titleField}</label>
        <input
          ref={field}
          id={`${id}-title`}
          type="text"
          className="editor__name"
          value={written.title}
          aria-invalid={isTooLong}
          aria-describedby={isTooLong ? `${id}-long` : undefined}
          onChange={(event) => setWritten({ ...written, title: event.target.value })}
        />
      </div>
      <div className="template-row__field">
        <label htmlFor={`${id}-game`}>{texts.gameField}</label>
        <input
          id={`${id}-game`}
          type="text"
          className="editor__name"
          value={written.game}
          onChange={(event) => setWritten({ ...written, game: event.target.value })}
        />
      </div>
      <button type="submit" className="settings-window__button editor__save" disabled={isTooLong}>
        {texts.done}
      </button>
      {isTooLong && (
        <p id={`${id}-long`} className="settings-window__hints" role="status">
          {texts.titleTooLong}
        </p>
      )}
    </form>
  );
}

/** A template of the list, and what can be done with it: one that cannot be on the panel is only deleted until it is mended. */
export function TemplateRow(props: TemplateRowProps) {
  const { template, own, onPanel, panelOff, locked, renaming, onPut, onEdit, onDuplicate, onDelete, onRename } = props;
  const { library: texts } = useTexts();
  const { key, label, game, applications, problem } = template;
  const [isOpen, setIsOpen] = useState(renaming);
  const row = useRef<HTMLLIElement>(null);
  const tool = useRef<HTMLButtonElement>(null);
  const hadFocus = useRef(false);
  const leave = () => {
    hadFocus.current = row.current?.contains(document.activeElement) === true;
    setIsOpen(false);
  };
  useEffect(() => setIsOpen(renaming), [renaming]);
  // It stays open until the new title is there: one that is refused can be mended.
  const said = useRef({ label, game });
  useEffect(() => {
    if (said.current.label !== label || said.current.game !== game) leave();
    said.current = { label, game };
  }, [label, game]);
  // The field goes with its focus: it goes back to what opened it.
  useEffect(() => {
    if (!isOpen && hadFocus.current) tool.current?.focus();
    hadFocus.current = false;
  }, [isOpen]);
  // Without a title it goes by its folder, whose mark is no part of a name.
  const title = label === key ? label.replace(/\/$/, "") : label;
  if (isOpen) {
    return (
      <li ref={row} className="template-row" data-on-panel={onPanel || undefined}>
        <TitleFields
          title={title}
          game={game}
          onLeave={leave}
          onDone={(newTitle, newGame) => {
            if (newTitle === null && newGame === null) return leave();
            onRename(newTitle, newGame);
          }}
        />
      </li>
    );
  }
  const about = [game, applications.length > 0 ? texts.usedBy(applications) : ""].filter((text) => text !== "");
  return (
    <li ref={row} className="template-row" data-on-panel={onPanel || undefined}>
      <div className="template-row__what">
        <span className="settings-window__label">{label}</span>
        {about.length > 0 && <span className="settings-window__hints">{about.join(" · ")}</span>}
        {problem !== null && (
          <p className="settings-window__problem">
            <ReasonText reason={problem} />
          </p>
        )}
      </div>
      {onPanel && (
        <>
          <span className="template-row__mark">{panelOff ? texts.ready : texts.onPanel}</span>
          <button type="button" className="settings-window__button" aria-label={texts.editOne(label)} onClick={onEdit}>
            {texts.edit}
          </button>
        </>
      )}
      {!onPanel && problem === null && (
        <button
          type="button"
          className="settings-window__button"
          aria-label={texts.putOne(label)}
          disabled={locked}
          onClick={onPut}
        >
          {texts.put}
        </button>
      )}
      {own && (
        <button
          ref={tool}
          type="button"
          className="template-row__tool"
          aria-label={texts.renameOne(label)}
          title={texts.rename}
          disabled={problem !== null}
          onClick={() => setIsOpen(true)}
        >
          <Sign name="pencil" />
        </button>
      )}
      <button
        type="button"
        className="template-row__tool"
        aria-label={texts.duplicateOne(label)}
        title={texts.duplicate}
        disabled={problem !== null}
        onClick={onDuplicate}
      >
        <Sign name="copy" />
      </button>
      {own && (
        <button
          type="button"
          className="template-row__tool"
          aria-label={texts.deleteOne(label)}
          title={texts.delete}
          onClick={onDelete}
        >
          <Sign name="remove" />
        </button>
      )}
    </li>
  );
}
