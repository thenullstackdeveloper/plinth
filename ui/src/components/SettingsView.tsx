import { type MouseEvent, type ReactNode, useCallback, useEffect, useRef, useState } from "react";

import {
  type ContrastFailure,
  type Display,
  type DisplaySettings,
  type KeySize,
  type LanguageSettings,
  type LayoutMode,
  type MotionMode,
  type SidebarSide,
  displaySettings,
  languageSettings,
  listDisplays,
  onPanelChanged,
  onSettingsChanged,
  setDisplaySettings,
  setKeySize,
  setLanguage,
  setLayout,
  setKeepMouseOff,
  setMotion,
  setSidebarSide,
  templateChecks,
} from "../adapters/panelApi";
import { mainDisplay } from "../displayMap";
import { useTexts } from "../texts";
import { DisplayMap } from "./DisplayMap";
import { PanelMiniature } from "./PanelMiniature";

/** Whether the panel covers its display or is a window on it, as the settings name them. */
const SHOWN_AS: { fullScreen: boolean; label: string }[] = [
  { fullScreen: true, label: "Full screen" },
  { fullScreen: false, label: "Window" },
];

/** The room the small panel has, under the map. */
const MINIATURE = { width: 380, height: 132 };

/** The key sizes, smallest first, as the settings name them. */
const KEY_SIZES: { size: KeySize; label: string }[] = [
  { size: "small", label: "Small" },
  { size: "medium", label: "Medium" },
  { size: "large", label: "Large" },
];

/** The layouts, the default first, as the settings name them. */
const LAYOUTS: { layout: LayoutMode; label: string }[] = [
  { layout: "fill", label: "Fill screen" },
  { layout: "fixed", label: "Fixed keys" },
];

/**
 * What `Key size` means now, in one line: that `Fill screen` does not count it, that the template
 * sets its own, or which sizes are too big for the panel and what happens to the saved one if it is
 * one of them.
 */
function keySizeLine({ layout, keySize, keysThatFit, templateSetsKeys }: DisplaySettings): string {
  if (layout === "fill") return "Only for Fixed keys: Fill screen sizes keys itself";
  if (templateSetsKeys) return "This template sets its own key size";
  if (keysThatFit.includes("large")) return "The size of every key";
  const waits = !keysThatFit.includes(keySize);
  if (keysThatFit.includes("medium")) return `Large is too big here${waits ? ". It returns where it fits" : ""}`;
  const saved = KEY_SIZES.find(({ size }) => size === keySize)?.label;
  return `Only Small fits here${waits ? `. ${saved} returns where it fits` : ""}`;
}

/** The sides of the sidebar, as the settings name them. */
const SIDEBAR_SIDES: { side: SidebarSide; label: string }[] = [
  { side: "left", label: "Left" },
  { side: "right", label: "Right" },
];

/** The rows and keys that fit the panel, `1 row` and `1 key` in the singular. */
function fitLine(rows: number, cols: number): string {
  const rowWord = rows === 1 ? "row" : "rows";
  const keyWord = cols === 1 ? "key" : "keys";
  return `Your panel fits up to ${rows} ${rowWord} × ${cols} ${keyWord}`;
}

/** How the panel can move, the default first, as the settings name them, with what each does. */
const MOTIONS: { motion: MotionMode; label: string; hint: string }[] = [
  { motion: "always", label: "Always animate", hint: "Slides and zooms even when Windows asks for less motion" },
  { motion: "system", label: "Follow Windows", hint: "Slides and zooms unless Windows asks for less motion" },
  { motion: "reduced", label: "Reduce motion", hint: "Fades instead of sliding or zooming" },
];

/**
 * Reads the settings again every time the panel changes or a press on it
 * changes a setting shown here (its mouse button, or its side), and stops
 * listening when the view goes. A subscription that resolves after that is
 * stopped as soon as it does.
 */
function useSettingsChanges(read: () => void) {
  useEffect(() => {
    let gone = false;
    const stops: (() => void)[] = [];
    for (const subscribe of [onPanelChanged, onSettingsChanged]) {
      void subscribe(read).then((stop) => {
        if (gone) stop();
        else stops.push(stop);
      });
    }
    return () => {
      gone = true;
      stops.forEach((stop) => stop());
    };
  }, [read]);
}

/**
 * A pair that falls short as one line: the button, or `theme`, the two
 * tokens, the ratio with one decimal and the one it needs:
 * `danger_key · color.button.text.rest on color.button.background.rest · 2.1:1 (needs 4.5:1)`.
 */
function contrastLine(failure: ContrastFailure): string {
  const ratio = failure.ratio.toFixed(1);
  return `${failure.component ?? "theme"} · ${failure.foreground} on ${failure.background} · ${ratio}:1 (needs ${failure.required}:1)`;
}

/**
 * The pairs of a template's colours that fall short of their contrast under
 * `heading`, one line each; `none` when there are none, or nothing at all
 * without it. A warning: the template is used as it is.
 */
export function ContrastProblems(props: { heading: string; failures: ContrastFailure[]; none?: string }) {
  if (props.failures.length === 0 && props.none === undefined) return null;
  return (
    <section className="import-view__notes" aria-label={props.heading}>
      <h2 className="import-view__heading">{props.heading}</h2>
      {props.failures.length === 0 ? (
        <p className="import-view__summary">{props.none}</p>
      ) : (
        <ul className="import-view__list">
          {props.failures.map((failure, index) => (
            <li className="import-view__note" key={index}>
              {contrastLine(failure)}
            </li>
          ))}
        </ul>
      )}
    </section>
  );
}

/** `\\.\DISPLAY6` as the settings name it: `DISPLAY6`. */
function displayName(id: string): string {
  return id.replace(/^\\\\\.\\/, "");
}

/**
 * The language Plinth and its templates speak: the system's, which says which one that is, or one
 * of those there are, each by its own name. With only one there is nothing to choose.
 */
function LanguageSetting({ onError }: { onError: (reason: string | null) => void }) {
  const { language } = useTexts().settings;
  const [settings, setSettings] = useState<LanguageSettings | null>(null);
  // Without an answer, the setting is not shown.
  useEffect(() => {
    languageSettings().then(setSettings, () => {});
  }, []);
  if (settings === null || settings.offered.length < 2) return null;
  const { chosen, system, offered } = settings;
  const name = offered.find(({ tag }) => tag === system)?.name ?? system;
  return (
    <label className="settings-window__setting settings-window__language">
      <span className="settings-window__label">{language.title}</span>
      <select
        className="settings-window__select"
        value={chosen ?? ""}
        onChange={(event) =>
          void setLanguage(event.target.value || null).then(
            (saved) => {
              setSettings(saved);
              onError(null);
            },
            (e: unknown) => onError(String(e)),
          )
        }
      >
        <option value="">{language.system(name)}</option>
        {offered.map(({ tag, name }) => (
          <option key={tag} value={tag} lang={tag}>
            {name}
          </option>
        ))}
      </select>
    </label>
  );
}

/** What the map and the lines under it say, from what is saved and the displays connected. */
function panelPlace(settings: DisplaySettings, displays: Display[]) {
  const main = mainDisplay(displays);
  const { monitor, placed } = settings;
  const found = displays.findIndex((display) => display.id === monitor);
  const missing = monitor !== null && found === -1 ? monitor : null;
  // The window on the main display is saved without one, whatever it is.
  const chosen = missing !== null ? null : monitor === null ? main : found;
  // With no display saved the panel is that window, even if `fullScreen` came with it.
  const fullScreen = monitor !== null && settings.fullScreen;
  const on = displays[placed.monitor === null ? main : displays.findIndex((d) => d.id === placed.monitor)];
  return {
    main,
    missing,
    chosen: chosen === -1 ? null : chosen,
    fullScreen,
    where: `${placed.fullScreen ? "Full screen" : "Window"} on ${on?.name ?? "the main display"}`,
    /** The chosen display, connected but with the panel elsewhere. */
    unfit:
      monitor !== null && missing === null && (placed.monitor !== monitor || placed.fullScreen !== fullScreen)
        ? displays[found].name
        : null,
  };
}

/**
 * One choice of a group: a radio whose label is the button drawn. `onPick` is
 * for another choice; `onKeep`, for the checked one picked again, with a click or with the space bar,
 * which clicks no radio that is already checked.
 */
function Option(props: {
  name: string;
  label: string;
  checked: boolean;
  disabled?: boolean;
  onPick: () => void;
  onKeep?: () => void;
}) {
  return (
    <label className="settings-window__option">
      <input
        type="radio"
        name={props.name}
        disabled={props.disabled}
        checked={props.checked}
        onChange={props.onPick}
        onClick={props.checked ? props.onKeep : undefined}
        onKeyDown={(event) => {
          if (event.key !== " " || !props.checked || props.onKeep === undefined) return;
          event.preventDefault();
          if (!event.repeat) props.onKeep();
        }}
      />
      {props.label}
    </label>
  );
}

/** A setting with its choices in one row, and the lines that explain it, by their ids. */
function Setting(props: {
  title: string;
  hints?: { id: string; text: ReactNode }[];
  stacked?: boolean;
  children: ReactNode;
}) {
  const { hints = [] } = props;
  return (
    <fieldset
      className="settings-window__setting"
      data-stacked={props.stacked}
      aria-describedby={hints.length === 0 ? undefined : hints.map(({ id }) => id).join(" ")}
    >
      <legend className="settings-window__label">{props.title}</legend>
      {hints.length > 0 && (
        <div className="settings-window__hints">
          {hints.map(({ id, text }) => (
            <span id={id} key={id}>
              {text}
            </span>
          ))}
        </div>
      )}
      <div className="settings-window__options-row">{props.children}</div>
    </fieldset>
  );
}

/**
 * The settings of the panel: on the left where it goes, a map of the
 * displays, a line that says where it is now and the panel itself, small; on
 * the right the rest. Every
 * change is sent at once, and what Rust answers is what is shown; a change it
 * refuses goes to `onError`, and the saved choice stays. Any choice picked
 * clears it, the checked one included, which sends nothing.
 *
 * `Window` on the main display is saved as no display at all, so it follows
 * the main display wherever Windows puts it. Picking another display keeps
 * `Full screen` or `Window`. A saved display that is not connected is kept and
 * shown under the map, checked but disabled, with the panel as a window
 * meanwhile: `Full screen` waits for it, `Window` gives it up, and a display
 * picked then gets the panel as a window. If the saved one is connected but
 * no template fits it, a line says so.
 *
 * `Key size` only counts with `Fixed keys`, and there the one checked is the
 * one the panel uses: those that do not fit are disabled, and picking the one
 * checked saves it in place of a larger one that waits for room. With
 * `Fill screen`, or with a template that sets its own keys, all are disabled
 * and the saved one is checked. A line says which it is.
 *
 * Everything is read again when the panel changes and when a press on it
 * changes a setting shown here. `Template check` lists the pairs of the active
 * template's colours that fall short of their contrast, or says there are
 * none; it only warns.
 */
export function SettingsView({ onError }: { onError: (reason: string | null) => void }) {
  const [displays, setDisplays] = useState<Display[] | null>(null);
  const [settings, setSettings] = useState<DisplaySettings | null>(null);
  const [checks, setChecks] = useState<ContrastFailure[] | null>(null);
  /** The last read asked for: an older answer that comes later is not shown. */
  const reading = useRef(0);
  const read = useCallback(() => {
    const turn = ++reading.current;
    Promise.all([listDisplays(), displaySettings()]).then(
      ([list, saved]) => {
        if (turn !== reading.current) return;
        setDisplays(list);
        setSettings(saved);
      },
      (e: unknown) => onError(String(e)),
    );
    // Without an answer, the template check is not shown.
    templateChecks().then(setChecks, () => {});
  }, [onError]);
  useSettingsChanges(read);
  useEffect(read, [read]);

  /** Shows what Rust saved, or why it refused. */
  const answer = (request: Promise<DisplaySettings>) => {
    request.then(
      (saved) => {
        setSettings(saved);
        onError(null);
      },
      (e: unknown) => onError(String(e)),
    );
  };
  const dismiss = (event: MouseEvent) => {
    if (event.target instanceof HTMLInputElement) onError(null);
  };

  // The key size changes nothing now: the layout or the template sets the keys.
  const keysAreSet = settings !== null && (settings.layout === "fill" || settings.templateSetsKeys);
  const place = displays !== null && settings !== null ? panelPlace(settings, displays) : null;
  const sendPlace = (index: number | null, fullScreen: boolean) => {
    if (displays === null || settings === null || place === null) return;
    const window = !fullScreen && (index === null || index === place.main);
    const monitor = window || index === null ? null : displays[index].id;
    answer(setDisplaySettings({ ...settings, monitor, fullScreen }));
  };

  return (
    <div className="settings-window__body" onClick={dismiss}>
      <div className="settings-window__map">
        {displays !== null && settings !== null && place !== null && (
          <>
            <DisplayMap
              displays={displays}
              chosen={place.chosen}
              fullScreen={place.missing === null && place.fullScreen}
              onPick={(index) => sendPlace(index, place.missing === null && place.fullScreen)}
            />
            {place.missing !== null && (
              <div className="settings-window__missing">
                <label>
                  <input type="radio" name="display" disabled checked readOnly />
                  {displayName(place.missing)} · not connected
                </label>
                <p>The panel is a window on the main display until it is back.</p>
              </div>
            )}
            {place.unfit !== null && (
              <p className="settings-window__missing">
                No template fits {place.unfit}. The panel is a window on the main display.
              </p>
            )}
            <p className="settings-window__where">{place.where}</p>
            <PanelMiniature width={settings.panelWidth} height={settings.panelHeight} box={MINIATURE} />
          </>
        )}
      </div>
      <div className="settings-window__options">
        {displays !== null && settings !== null && place !== null && (
          <>
            <Setting title="Show as">
              {SHOWN_AS.map(({ fullScreen, label }) => (
                <Option
                  key={label}
                  name="shown-as"
                  label={label}
                  disabled={fullScreen && (place.chosen === null || displays[place.chosen].id === null)}
                  checked={place.fullScreen === fullScreen}
                  onPick={() => sendPlace(place.chosen, fullScreen)}
                  // Kept, the window stops depending on a display: on a missing one it is given up for
                  // the main one, and on the main one it follows whichever that is.
                  onKeep={
                    !fullScreen && settings.monitor !== null && (place.missing !== null || place.chosen === place.main)
                      ? () => sendPlace(null, false)
                      : undefined
                  }
                />
              ))}
            </Setting>
            <Setting title="Sidebar side">
              {SIDEBAR_SIDES.map(({ side, label }) => (
                <Option
                  key={side}
                  name="sidebar-side"
                  label={label}
                  checked={settings.sidebarSide === side}
                  onPick={() => answer(setSidebarSide(side))}
                />
              ))}
            </Setting>
            <div className="settings-window__setting">
              <label className="settings-window__switch-label">
                <span className="settings-window__label">Keep the mouse off the panel</span>
                <input
                  className="settings-window__switch"
                  type="checkbox"
                  aria-describedby="mouse-hint"
                  checked={settings.keepMouseOff}
                  onChange={(event) => answer(setKeepMouseOff(event.target.checked))}
                />
              </label>
              <span className="settings-window__hints" id="mouse-hint">
                Only while the panel is full screen, on a display that is not the main one
              </span>
            </div>
            <Setting title="Layout">
              {LAYOUTS.map(({ layout, label }) => (
                <Option
                  key={layout}
                  name="layout"
                  label={label}
                  checked={settings.layout === layout}
                  onPick={() => answer(setLayout(layout))}
                />
              ))}
            </Setting>
            <Setting
              title="Key size"
              hints={[
                { id: "key-size-hint", text: keySizeLine(settings) },
                { id: "fit-hint", text: fitLine(settings.fitRows, settings.fitCols) },
              ]}
            >
              {KEY_SIZES.map(({ size, label }) => (
                <Option
                  key={size}
                  name="key-size"
                  label={label}
                  disabled={keysAreSet || !settings.keysThatFit.includes(size)}
                  checked={size === (keysAreSet ? settings.keySize : settings.keyInUse)}
                  onPick={() => answer(setKeySize(size))}
                  onKeep={size === settings.keySize ? undefined : () => answer(setKeySize(size))}
                />
              ))}
            </Setting>
            <Setting
              title="Animations"
              stacked
              hints={[{ id: "motion-hint", text: MOTIONS.find(({ motion }) => motion === settings.motion)?.hint }]}
            >
              {MOTIONS.map(({ motion, label }) => (
                <Option
                  key={motion}
                  name="motion"
                  label={label}
                  checked={settings.motion === motion}
                  onPick={() => answer(setMotion(motion))}
                />
              ))}
            </Setting>
            <LanguageSetting onError={onError} />
          </>
        )}
        {checks !== null && (
          <ContrastProblems heading="Template check" failures={checks} none="No contrast problems" />
        )}
      </div>
    </div>
  );
}
