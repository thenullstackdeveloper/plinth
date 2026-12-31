import { type ReactNode, useCallback, useEffect, useRef, useState } from "react";

import {
  displaySettings,
  listDisplays,
  listTemplates,
  onPanelChanged,
  onSettingsChanged,
  onTemplateError,
  type Reason,
  reasonOf,
  setTemplate,
  startupErrors,
  type TemplateChoice,
  type TemplateError,
  type TemplateList,
} from "../adapters/panelApi";
import { useEditorStore } from "../store/editorStore";
import { subscription } from "../subscription";
import { type Texts, useTexts } from "../texts";
import { WithNames } from "./WithNames";

/** Whether the display the user chose is missing now. Without an answer, it is not. */
async function displayIsMissing(): Promise<boolean> {
  try {
    const [displays, { monitor }] = await Promise.all([listDisplays(), displaySettings()]);
    return monitor !== null && !displays.some((display) => display.id === monitor);
  } catch {
    return false;
  }
}

/**
 * What is said under the template: that it cannot be changed, that the panel is asking, which
 * application has its own there, or why the one the user chose is not there. One at a time, what
 * matters most to who is about to choose. Off this computer the panel follows no application.
 */
function lineUnder(
  { app, waiting, locked, panelOff, question, builtin, user }: TemplateList,
  missing: boolean,
  { common, settings: { template } }: Texts,
): string | null {
  if (locked) return common.locked;
  if (question !== null) return template.asking(question.label);
  if (app !== null && !panelOff) return waiting === null ? template.inUse(app) : template.inUseOver(app, waiting.label);
  if (waiting === null) return null;
  if (missing) return template.missing(waiting.label);
  // Off this computer it may only wait for the application that was in use then: the list says if it is all right.
  const isFine = [...builtin, ...user].find(({ key }) => key === waiting.key)?.problem === null;
  return panelOff && isFine ? null : template.refused(waiting.label);
}

/** The templates of a folder under its name, as the tray's menu groups them. */
function Group(props: { label: string; templates: TemplateChoice[]; none?: ReactNode }) {
  return (
    <optgroup label={props.label}>
      {props.templates.length === 0 && props.none}
      {props.templates.map(({ key, label }) => (
        <option key={key} value={key}>
          {label}
        </option>
      ))}
    </optgroup>
  );
}

/** The templates of both folders, to choose one in a `select`. */
export function TemplateGroups({ builtin, user }: Pick<TemplateList, "builtin" | "user">) {
  const { common } = useTexts();
  return (
    <>
      <Group label={common.builtIn} templates={builtin} />
      <Group label={common.myTemplates} templates={user} none={<option disabled>{common.none}</option>} />
    </>
  );
}

/**
 * The template on the panel, and those that can take its place, in the
 * groups and with the names of the tray's menu. Picking one puts it on the
 * panel at once; one that does not load or fit is refused with its reason,
 * to `onError`, and the panel keeps its own. While an application has its own
 * there, the panel asks first; while it is locked, none can be picked. A line
 * says so (`lineUnder`).
 *
 * The list is read again when the panel changes, by the tray or by itself,
 * and when the window gets the focus back: the folders may have changed
 * meanwhile. While a pick is being answered another is not taken.
 *
 * What was asked for in the tray and did not load, or was not all deleted once the settings
 * were closed, is told on the panel; with it off this computer, to `onError`, also what failed before this window was open, all of it at once.
 */
export function TemplatePicker({ onError }: { onError: (reason: Reason | Reason[] | null) => void }) {
  const texts = useTexts();
  const [list, setList] = useState<TemplateList | null>(null);
  const [missing, setMissing] = useState(false);
  /** The one picked, shown at once, while it is being answered. */
  const [picked, setPicked] = useState<string | null>(null);
  /** The last read asked for: an older answer that comes later is not shown. */
  const reading = useRef(0);
  const latest = useRef(Promise.resolve());
  /** Reads the list again; it ends once what is shown is the last answer, also if another read overtakes this one. */
  const read = useCallback(() => {
    const turn = ++reading.current;
    const answer = async (): Promise<void> => {
      try {
        const [templates, gone] = await Promise.all([listTemplates(), displayIsMissing()]);
        if (turn !== reading.current) return latest.current;
        setList(templates);
        setMissing(gone);
      } catch (e) {
        if (turn !== reading.current) return latest.current;
        onError(reasonOf(e));
      }
    };
    latest.current = answer();
    return latest.current;
  }, [onError]);

  useEffect(() => {
    void read();
    const again = () => void read();
    window.addEventListener("focus", again);
    const stops = [subscription(onPanelChanged(again)), subscription(onSettingsChanged(again))];
    return () => {
      window.removeEventListener("focus", again);
      stops.forEach((stop) => stop());
    };
  }, [read]);

  const { title } = texts.panel.templateError;
  const { deleteOne, stillUsed } = texts.library;
  const panelOff = list?.panelOff === true;
  useEffect(() => {
    if (!panelOff) return;
    let said: TemplateError[] = [];
    const say = (errors: TemplateError[]) => {
      said = errors;
      onError(
        errors.map(({ name, message, original, deleting }) => {
          // One that was not all deleted did load.
          const what = deleting === undefined ? title(name) : deleteOne(`\`${name}\``);
          const still = deleting === undefined || deleting.length === 0 ? "" : `${stillUsed(deleting)} `;
          return { message: `${what}: ${still}${message}`, original };
        }),
      );
    };
    /** Says all that Rust kept, once. */
    const ask = async (told?: TemplateError) => {
      const kept = await startupErrors().catch(() => []);
      if (kept.length > 0) say(kept);
      // It was kept too: if it is no longer, what is said has it already.
      else if (told !== undefined && !said.some(({ name, message }) => name === told.name && message === told.message)) {
        say([told]);
      }
    };
    const listening = onTemplateError((error) => void ask(error));
    // What failed before this was listening.
    void listening.then(() => ask()).catch(() => {});
    return subscription(listening);
  }, [panelOff, onError, title, deleteOne, stillUsed]);

  const pick = async (key: string) => {
    if (picked !== null) return;
    setPicked(key);
    onError(null);
    try {
      await setTemplate(key);
      await read();
    } catch (e) {
      onError(reasonOf(e));
    } finally {
      setPicked(null);
    }
  };

  if (list === null) return null;
  const { active, builtin, user } = list;
  const line = lineUnder(list, missing, texts);
  const listed = active !== null && [...builtin, ...user].some(({ key }) => key === active.key);
  return (
    <header className="settings-window__head">
      <label className="settings-window__template">
        <span className="settings-window__label">{texts.settings.template.title}</span>
        <select
          className="settings-window__select"
          value={picked ?? (listed ? active.key : "")}
          aria-busy={picked !== null}
          disabled={list.locked}
          onChange={(event) => {
            const key = event.target.value;
            // The changes of the buttons would be lost with the template.
            useEditorStore.getState().leave((now) => void pick(now(key)));
          }}
        >
          {/* A select whose value is not in it would show another one as chosen. */}
          {!listed && (
            <option value="" disabled>
              {active?.label ?? list.embedded}
            </option>
          )}
          <TemplateGroups builtin={builtin} user={user} />
        </select>
      </label>
      {line !== null && (
        <p className="settings-window__waiting">
          <WithNames text={line} />
        </p>
      )}
    </header>
  );
}
