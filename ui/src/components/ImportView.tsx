import { useEffect, useState } from "react";

import {
  type ImportDone,
  type ImportNote,
  type ImportSummary,
  importAccept,
  importCancel,
  importSummary,
} from "../adapters/panelApi";

/** Where a note was: its page, and its cell when it was a key. */
function place(note: ImportNote): string {
  if (note.position === null) return note.page;
  const [row, col] = note.position.split(",");
  return `${note.page}, row ${row}, column ${col}`;
}

/** The notes of one kind under `heading`, each with its title, where it was and why. Nothing when there are none. */
function NoteList(props: { heading: string; notes: ImportNote[] }) {
  if (props.notes.length === 0) return null;
  return (
    <section className="import-view__notes" aria-label={props.heading}>
      <h2 className="import-view__heading">{props.heading}</h2>
      <ul className="import-view__list">
        {props.notes.map((note, index) => (
          <li className="import-view__note" key={index}>
            <span className="import-view__note-title">{note.title === "" ? "Untitled" : note.title}</span>
            <span className="import-view__note-place">{place(note)}</span>
            <span className="import-view__note-reason">{note.reason}</span>
          </li>
        ))}
      </ul>
    </section>
  );
}

/** What was written and where, once imported. */
function Imported(props: { done: ImportDone }) {
  return (
    <>
      <p className="import-view__done" role="status">
        Imported to <code>{props.done.path}</code>.{" "}
        {props.done.inMyTemplates
          ? "It is in My templates, in the tray menu."
          : "To pick it in the tray, move it to My templates (Open templates folder)."}
      </p>
      {props.done.launchersError !== null && (
        <p className="import-view__error" role="alert">
          {props.done.launchersError}
        </p>
      )}
    </>
  );
}

/**
 * The import window: the Stream Deck profile being imported, the template it makes and every
 * key left out or changed, as Rust prepared it. `Import` asks where to put the template and shows
 * where it went; a folder not picked changes nothing. `Cancel` lets the import go and closes the
 * window, and so does `Close` once imported. A profile that cannot be imported shows only why,
 * with no `Import`.
 */
export function ImportView() {
  const [summary, setSummary] = useState<ImportSummary | null>(null);
  const [done, setDone] = useState<ImportDone | null>(null);
  const [failure, setFailure] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);

  useEffect(() => {
    importSummary().then(setSummary, (e: unknown) => setFailure(String(e)));
  }, []);

  const accept = () => {
    setBusy(true);
    setFailure(null);
    importAccept([])
      .then(
        (answer) => {
          if (answer.path !== null) setDone(answer);
        },
        (e: unknown) => setFailure(String(e)),
      )
      .finally(() => setBusy(false));
  };
  const close = () => {
    importCancel().catch((e: unknown) => setFailure(String(e)));
  };

  const ready = summary !== null && summary.error === null;
  const lost = summary?.notes.filter((note) => note.kind === "lost") ?? [];
  const changed = summary?.notes.filter((note) => note.kind === "changed") ?? [];

  return (
    <div className="import-view">
      <h1 className="import-view__title">Import Stream Deck profile</h1>
      {summary !== null && summary.error !== null && (
        <p className="import-view__error" role="alert">
          {summary.error}
        </p>
      )}
      {ready && done === null && (
        <>
          <p className="import-view__summary">
            <strong>{summary.profile}</strong> becomes the template <strong>{summary.folderName}</strong>, with{" "}
            {summary.pages === 1 ? "1 page" : `${summary.pages} pages`} and{" "}
            {summary.buttons === 1 ? "1 button" : `${summary.buttons} buttons`}.
          </p>
          {summary.notes.length === 0 && <p>Everything in the profile is imported.</p>}
          <NoteList heading="Left out" notes={lost} />
          <NoteList heading="Changed" notes={changed} />
        </>
      )}
      {done !== null && <Imported done={done} />}
      {failure !== null && (
        <p className="import-view__error" role="alert">
          {failure}
        </p>
      )}
      <div className="import-view__buttons">
        {ready && done === null ? (
          <>
            <button type="button" className="import-view__button" onClick={close}>
              Cancel
            </button>
            <button type="button" className="import-view__button" onClick={accept} disabled={busy}>
              Import
            </button>
          </>
        ) : (
          <button type="button" className="import-view__button" onClick={close}>
            Close
          </button>
        )}
      </div>
    </div>
  );
}
