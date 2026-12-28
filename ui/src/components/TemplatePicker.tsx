import { type ReactNode, useCallback, useEffect, useRef, useState } from "react";

import {
  displaySettings,
  listDisplays,
  listTemplates,
  onPanelChanged,
  onSettingsChanged,
  setTemplate,
  type TemplateChoice,
  type TemplateList,
} from "../adapters/panelApi";
import { subscription } from "../subscription";

/** The name of the template compiled into Plinth, which has no file. */
const EMBEDDED = "desktop";

/** Whether the display the user chose is missing now. Without an answer, it is not. */
async function displayIsMissing(): Promise<boolean> {
  try {
    const [displays, { monitor }] = await Promise.all([listDisplays(), displaySettings()]);
    return monitor !== null && !displays.some((display) => display.id === monitor);
  } catch {
    return false;
  }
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
  return (
    <>
      <Group label="Built-in" templates={builtin} />
      <Group label="My templates" templates={user} none={<option disabled>(none)</option>} />
    </>
  );
}

/**
 * The template on the panel, and those that can take its place, in the
 * groups and with the names of the tray's menu. Picking one puts it on the
 * panel at once; one that does not load or fit is refused with its reason,
 * to `onError`, and the panel keeps its own. While the one the user chose is
 * not on the panel, a line says which it is and why, unless an application
 * in use has its own there.
 *
 * The list is read again when the panel changes, by the tray or by itself,
 * and when the window gets the focus back: the folders may have changed
 * meanwhile. While a pick is being answered another is not taken.
 */
export function TemplatePicker({ onError }: { onError: (reason: string | null) => void }) {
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
        onError(String(e));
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

  const pick = async (key: string) => {
    if (picked !== null) return;
    setPicked(key);
    onError(null);
    try {
      await setTemplate(key);
      await read();
    } catch (e) {
      onError(String(e));
    } finally {
      setPicked(null);
    }
  };

  if (list === null) return null;
  const { active, app, waiting, builtin, user } = list;
  const listed = active !== null && [...builtin, ...user].some(({ key }) => key === active.key);
  return (
    <header className="settings-window__head">
      <label className="settings-window__template">
        <span className="settings-window__label">Template</span>
        <select
          className="settings-window__select"
          value={picked ?? (listed ? active.key : "")}
          aria-busy={picked !== null}
          onChange={(event) => void pick(event.target.value)}
        >
          {/* A select whose value is not in it would show another one as chosen. */}
          {!listed && (
            <option value="" disabled>
              {active?.label ?? EMBEDDED}
            </option>
          )}
          <TemplateGroups builtin={builtin} user={user} />
        </select>
      </label>
      {waiting !== null && app === null && (
        <p className="settings-window__waiting">
          `{waiting.label}` {missing ? "comes back with its display." : "is not on the panel: it does not load or fit."}
        </p>
      )}
    </header>
  );
}
