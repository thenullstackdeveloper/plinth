import { useEffect, useState } from "react";

import {
  type ImportDone,
  type ImportLauncher,
  type ImportNote,
  type ImportSummary,
  importAccept,
  importCancel,
  importSummary,
  saveImportReport,
} from "../adapters/panelApi";
import { type Texts, useTexts } from "../texts";
import { ContrastProblems } from "./SettingsView";
import { WithNames } from "./WithNames";

/** Where a note was: its page, and its cell when it was a key. */
function place(note: ImportNote, texts: Texts["importing"]): string {
  if (note.position === null) return note.page;
  const [row, col] = note.position.split(",");
  return texts.cell(note.page, row, col);
}

/** The notes of one kind under `heading`, each with its title, where it was and why. Nothing when there are none. */
function NoteList(props: { heading: string; notes: ImportNote[] }) {
  const texts = useTexts().importing;
  if (props.notes.length === 0) return null;
  return (
    <section className="import-view__notes" aria-label={props.heading}>
      <h2 className="import-view__heading">{props.heading}</h2>
      <ul className="import-view__list">
        {props.notes.map((note, index) => (
          <li className="import-view__note" key={index}>
            <span className="import-view__note-title">{note.title === "" ? texts.untitled : note.title}</span>
            <span className="import-view__note-place">{place(note, texts)}</span>
            <span className="import-view__note-reason">
              <WithNames text={note.reason} />
            </span>
          </li>
        ))}
      </ul>
    </section>
  );
}

/**
 * The launchers the template's keys open, each with its name, exactly what it opens and a
 * warning, and a box to tick, unticked until the user ticks it. Nothing when there are none.
 */
function LauncherList(props: {
  launchers: ImportLauncher[];
  ticked: ReadonlySet<string>;
  onTick: (name: string, ticked: boolean) => void;
}) {
  const texts = useTexts().importing.launchers;
  if (props.launchers.length === 0) return null;
  return (
    <section className="import-view__notes" aria-label={texts.title}>
      <h2 className="import-view__heading">{texts.title}</h2>
      <p className="import-view__summary">{texts.hint}</p>
      <ul className="import-view__list">
        {props.launchers.map((launcher) => (
          <li className="import-view__note" key={launcher.name}>
            <label className="settings-view__option">
              <input
                type="checkbox"
                checked={props.ticked.has(launcher.name)}
                onChange={(event) => props.onTick(launcher.name, event.target.checked)}
              />
              <span className="import-view__note-title">{launcher.name}</span>
            </label>
            <code className="import-view__note-place">{launcher.target}</code>
            <span className="import-view__note-reason">{texts.warning}</span>
          </li>
        ))}
      </ul>
    </section>
  );
}

/** What was written and where, once imported. */
function Imported(props: { done: ImportDone }) {
  const texts = useTexts().importing;
  const said = props.done.inMyTemplates ? texts.importedHere : texts.importedElsewhere;
  return (
    <>
      <p className="import-view__done" role="status">
        {said(<code>{props.done.path}</code>)}
      </p>
      {props.done.launchersError !== null && (
        <p className="import-view__error" role="alert">
          <WithNames text={props.done.launchersError} />
        </p>
      )}
    </>
  );
}

/**
 * The import window: the Stream Deck profile being imported, the template it makes, every key
 * left out or changed, the pairs of its colours that fall short of their contrast (a warning,
 * which its report keeps too) and the launchers it proposes, as Rust prepared it. `Import` asks where to
 * put the template and shows where it went, sending the launchers ticked, in their order; a
 * folder not picked changes nothing. A profile with nothing to import shows what was left out,
 * with `Save report…` instead of `Import`, which asks where to save its report and shows where it
 * went; a file not picked changes nothing. `Cancel` lets the import go and closes the window, and
 * so does `Close` once imported or saved. Another language asks Rust for the notes again, and keeps what was ticked. A profile that cannot be imported shows only why, with
 * no `Import`.
 */
export function ImportView() {
  const texts = useTexts().importing;
  const [summary, setSummary] = useState<ImportSummary | null>(null);
  const [done, setDone] = useState<ImportDone | null>(null);
  const [saved, setSaved] = useState<string | null>(null);
  const [failure, setFailure] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const [ticked, setTicked] = useState<ReadonlySet<string>>(new Set());

  useEffect(() => {
    let current = true;
    importSummary().then(
      (answer) => current && setSummary(answer),
      (e: unknown) => current && setFailure(String(e)),
    );
    return () => {
      current = false;
    };
  }, [texts]);

  const accept = () => {
    setBusy(true);
    setFailure(null);
    const launchers = (summary?.launchers ?? []).map((launcher) => launcher.name).filter((name) => ticked.has(name));
    importAccept(launchers)
      .then(
        (answer) => {
          if (answer.path !== null) setDone(answer);
        },
        (e: unknown) => setFailure(String(e)),
      )
      .finally(() => setBusy(false));
  };
  const saveReport = () => {
    setBusy(true);
    setFailure(null);
    saveImportReport()
      .then(
        (answer) => {
          if (answer.path !== null) setSaved(answer.path);
        },
        (e: unknown) => setFailure(String(e)),
      )
      .finally(() => setBusy(false));
  };
  const tick = (name: string, on: boolean) => {
    setTicked((before) => {
      const after = new Set(before);
      if (on) after.add(name);
      else after.delete(name);
      return after;
    });
  };
  const close = () => {
    importCancel().catch((e: unknown) => setFailure(String(e)));
  };

  const ready = summary !== null && summary.error === null;
  const finished = done !== null || saved !== null;
  const lost = summary?.notes.filter((note) => note.kind === "lost") ?? [];
  const changed = summary?.notes.filter((note) => note.kind === "changed") ?? [];

  return (
    <div className="import-view">
      <h1 className="import-view__title">{texts.title}</h1>
      {summary !== null && summary.error !== null && (
        <p className="import-view__error" role="alert">
          <WithNames text={summary.error} />
        </p>
      )}
      {ready && !finished && summary.reportOnly && (
        <>
          <p className="import-view__summary">
            {texts.nothing(<strong>{summary.profile}</strong>)}
          </p>
          <NoteList heading={texts.lost} notes={lost} />
          <NoteList heading={texts.changed} notes={changed} />
        </>
      )}
      {ready && !finished && !summary.reportOnly && (
        <>
          <p className="import-view__summary">
            {texts.becomes(
              <strong>{summary.profile}</strong>,
              <strong>{summary.folderName}</strong>,
              summary.pages,
              summary.buttons,
            )}
          </p>
          {summary.notes.length === 0 && <p>{texts.everything}</p>}
          <p className="import-view__summary">{texts.shortcuts}</p>
          <NoteList heading={texts.lost} notes={lost} />
          <NoteList heading={texts.changed} notes={changed} />
          <ContrastProblems heading={texts.contrast} failures={summary.contrast} />
          <LauncherList launchers={summary.launchers} ticked={ticked} onTick={tick} />
        </>
      )}
      {done !== null && <Imported done={done} />}
      {saved !== null && (
        <p className="import-view__done" role="status">
          {texts.saved(<code>{saved}</code>)}
        </p>
      )}
      {failure !== null && (
        <p className="import-view__error" role="alert">
          <WithNames text={failure} />
        </p>
      )}
      <div className="import-view__buttons">
        {ready && !finished ? (
          <>
            <button type="button" className="import-view__button" onClick={close}>
              {texts.cancel}
            </button>
            {summary.reportOnly ? (
              <button type="button" className="import-view__button" onClick={saveReport} disabled={busy}>
                {texts.saveReport}
              </button>
            ) : (
              <button type="button" className="import-view__button" onClick={accept} disabled={busy}>
                {texts.accept}
              </button>
            )}
          </>
        ) : (
          <button type="button" className="import-view__button" onClick={close}>
            {texts.close}
          </button>
        )}
      </div>
    </div>
  );
}
