import { type RefObject, useCallback, useEffect, useId, useRef, useState } from "react";

import {
  type Application,
  type Applications,
  chooseApplicationFile,
  listApplications,
  listTemplates,
  onPanelChanged,
  onSettingsChanged,
  openApplications,
  type OpenApplication,
  type Reason,
  reasonOf,
  removeApplication,
  setApplication,
  type TemplateList,
} from "../adapters/panelApi";
import { subscription } from "../subscription";
import { useTexts } from "../texts";
import { ReasonText } from "./ReasonText";
import { TemplateGroups } from "./TemplatePicker";
import { WithNames } from "./WithNames";

/** What a row asks for: its template, or to go. */
interface RowProps {
  name: string;
  program: string;
  /** The template it has, `null` before the first is chosen. */
  template: Application["template"] | null;
  problem: Reason | null;
  templates: TemplateList;
  onTemplate: (key: string) => void;
  onRemove: () => void;
  /** Back to the programs that are open, while it has no template. */
  onBack: () => void;
}

/** An application and the template it has, which is chosen here. */
function Row(props: RowProps) {
  const { name, program, template, problem, templates } = props;
  const why = useId();
  const { applications: texts } = useTexts();
  const pending = template === null;
  const note = pending ? texts.chooseToAdd : problem !== null && <ReasonText reason={problem} />;
  const listed = template !== null && [...templates.builtin, ...templates.user].some(({ key }) => key === template.key);
  return (
    <li className="settings-window__application" data-pending={pending || undefined}>
      <div className="settings-window__application-name">
        <span className="settings-window__label">{name}</span>
        <span className="settings-window__hints">{program}</span>
      </div>
      <select
        className="settings-window__select"
        aria-label={texts.templateFor(name)}
        aria-describedby={note === false ? undefined : why}
        value={listed ? template.key : ""}
        onChange={(event) => props.onTemplate(event.target.value)}
      >
        {/* A select whose value is not in it would show another one as chosen. */}
        {!listed && (
          <option value="" disabled>
            {template?.label ?? texts.choose}
          </option>
        )}
        <TemplateGroups builtin={templates.builtin} user={templates.user} />
      </select>
      {pending ? (
        <button type="button" className="settings-window__button" onClick={props.onBack}>
          {texts.back}
        </button>
      ) : (
        <button
          type="button"
          className="settings-window__button"
          data-remove
          aria-label={texts.removeOne(name)}
          onClick={props.onRemove}
        >
          {texts.remove}
        </button>
      )}
      {note !== false && (
        <p id={why} className={pending ? "settings-window__pending" : "settings-window__problem"}>
          {note}
        </p>
      )}
    </li>
  );
}

/** The programs open now, to pick one, or the file of one that is not. */
function AddApplication(props: {
  open: OpenApplication[] | null;
  onPick: (application: OpenApplication) => void;
  onFile: () => void;
  onCancel: () => void;
}) {
  const { applications: texts } = useTexts();
  const group = useRef<HTMLDivElement>(null);
  const ready = props.open !== null;
  useEffect(() => {
    if (ready) group.current?.querySelector("button")?.focus();
  }, [ready]);
  return (
    <div ref={group} className="settings-window__add" role="group" aria-label={texts.adding}>
      {props.open !== null && (
        <>
          {props.open.length === 0 && <p className="settings-window__hints">{texts.noneOpen}</p>}
          {props.open.length > 0 && (
            <div className="settings-window__open">
              {props.open.map((application) => (
                <button
                  key={application.program}
                  type="button"
                  className="settings-window__open-item"
                  aria-label={`${application.name}, ${application.title}, ${application.program}`}
                  onClick={() => props.onPick(application)}
                >
                  <span className="settings-window__label">{application.name}</span>{" "}
                  <span className="settings-window__hints">{application.title}</span>{" "}
                  <span className="settings-window__hints">{application.program}</span>
                </button>
              ))}
            </div>
          )}
          <p className="settings-window__hints">{texts.launcher}</p>
          <div className="settings-window__buttons">
            <button type="button" className="settings-window__button" onClick={props.onFile}>
              {texts.file}
            </button>
            <button type="button" className="settings-window__button" onClick={props.onCancel}>
              {texts.cancel}
            </button>
          </div>
        </>
      )}
    </div>
  );
}

/** What this section shows, read together: each row lists the templates there are. */
type Shown = { applications: Applications; templates: TemplateList };

/**
 * Reads the applications and the templates, again every time either may have
 * changed, and only shows the last answer. `also` is done with each read.
 */
function useApplications(onError: (reason: Reason) => void, also: RefObject<() => void>) {
  const [shown, setShown] = useState<Shown | null>(null);
  const reading = useRef(0);
  const read = useCallback(async () => {
    const turn = ++reading.current;
    also.current();
    try {
      const [applications, templates] = await Promise.all([listApplications(), listTemplates()]);
      if (turn === reading.current) setShown({ applications, templates });
    } catch (e) {
      if (turn === reading.current) onError(reasonOf(e));
    }
  }, [onError, also]);
  /** What a change answered: newer than any read that was on its way. */
  const take = (applications: Applications) => {
    reading.current++;
    setShown((before) => before && { ...before, applications });
  };
  useEffect(() => {
    const again = () => void read();
    again();
    window.addEventListener("focus", again);
    const stops = [subscription(onPanelChanged(again)), subscription(onSettingsChanged(again))];
    return () => {
      window.removeEventListener("focus", again);
      stops.forEach((stop) => stop());
    };
  }, [read]);
  return { shown, take };
}

/**
 * The applications with a template of their own, which the panel shows while
 * they are in front. Every change is sent at once and what Rust answers is
 * what is shown; one it refuses goes to `onError`, and all stays as it was.
 * One just added is sent once it has a template, not before.
 */
export function ApplicationsView({ onError }: { onError: (reason: Reason | null) => void }) {
  /** The programs open now while one is being added: `null` until they are read. */
  const [open, setOpen] = useState<OpenApplication[] | null>(null);
  const { applications: texts } = useTexts();
  const [adding, setAdding] = useState(false);
  /** The one picked that has no template yet. */
  const [picked, setPicked] = useState<OpenApplication | null>(null);
  const view = useRef<HTMLElement>(null);
  const addButton = useRef<HTMLButtonElement>(null);
  const openTurn = useRef(0);

  const readOpen = async () => {
    const turn = ++openTurn.current;
    try {
      const now = await openApplications();
      if (turn === openTurn.current) setOpen(now);
    } catch (e) {
      if (turn === openTurn.current) onError(reasonOf(e));
    }
  };
  const readOpenToo = useRef(() => {});
  useEffect(() => {
    readOpenToo.current = () => {
      if (adding) void readOpen();
    };
  });
  const { shown, take } = useApplications(onError, readOpenToo);

  /** Where the focus goes once what was pressed is no longer there. */
  const [focusNext, setFocusNext] = useState<{ row: number } | "picked" | "add" | null>(null);
  useEffect(() => {
    if (focusNext === null) return;
    const rows = view.current?.querySelectorAll("li") ?? [];
    if (focusNext === "picked") rows[rows.length - 1]?.querySelector("select")?.focus();
    else {
      const row = focusNext === "add" ? undefined : rows[Math.min(focusNext.row, rows.length - 1)];
      (row?.querySelector<HTMLButtonElement>("[data-remove]") ?? addButton.current)?.focus();
    }
    setFocusNext(null);
  }, [focusNext]);

  if (shown === null) return <section ref={view} className="settings-window__applications" aria-label={texts.title} />;
  const { applications, error } = shown.applications;
  // Added elsewhere meanwhile, it is one of the others.
  const pending = picked !== null && !applications.some(({ program }) => program === picked.program) ? picked : null;

  const change = async (request: Promise<Applications>) => {
    onError(null);
    try {
      take(await request);
      return true;
    } catch (e) {
      onError(reasonOf(e));
      return false;
    }
  };
  const remove = async (program: string, row: number) => {
    if (await change(removeApplication(program))) setFocusNext({ row });
  };
  const choose = async ({ program, name }: { program: string; name: string }, key: string) => {
    if ((await change(setApplication(program, name, key))) && program === picked?.program) setPicked(null);
  };
  const startAdding = () => {
    onError(null);
    setPicked(null);
    setOpen(null);
    setAdding(true);
    void readOpen();
  };
  const pick = (application: OpenApplication) => {
    openTurn.current++;
    setAdding(false);
    setPicked(application);
    setFocusNext("picked");
  };
  const pickFile = async () => {
    onError(null);
    try {
      const application = await chooseApplicationFile();
      if (application !== null) pick(application);
    } catch (e) {
      onError(reasonOf(e));
    }
  };

  return (
    <section ref={view} className="settings-window__applications" aria-label={texts.title}>
      {error !== null && (
        <p className="settings-window__problem">
          <WithNames text={error} />
        </p>
      )}
      {error === null && applications.length === 0 && pending === null && (
        <p className="settings-window__hints">{texts.empty}</p>
      )}
      {(applications.length > 0 || pending !== null) && (
        <ul className="settings-window__list" aria-label={texts.listed}>
          {/* One list, so that the row of the one picked stays the same, and keeps the focus, once it is saved. */}
          {[...applications, ...(pending === null ? [] : [{ ...pending, template: null, problem: null }])].map(
            ({ name, program, template, problem }, row) => (
              <Row
                key={program}
                {...{ name, program, template, problem }}
                templates={shown.templates}
                onTemplate={(key) => void choose({ name, program }, key)}
                onRemove={() => void remove(program, row)}
                onBack={startAdding}
              />
            ),
          )}
        </ul>
      )}
      {adding && (
        <AddApplication
          open={open}
          onPick={pick}
          onFile={() => void pickFile()}
          onCancel={() => {
            openTurn.current++;
            setAdding(false);
            setFocusNext("add");
          }}
        />
      )}
      {/* While the one picked waits for its template, the way back is in its row. */}
      {!adding && pending === null && (
        <div className="settings-window__buttons">
          <button
            ref={addButton}
            type="button"
            className="settings-window__button"
            disabled={error !== null}
            onClick={startAdding}
          >
            {texts.add}
          </button>
        </div>
      )}
    </section>
  );
}
