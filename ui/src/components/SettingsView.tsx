import { type RefObject, useCallback, useEffect, useRef, useState } from "react";

import {
  type ContrastFailure,
  type Display,
  type DisplaySettings,
  type KeySize,
  type LayoutMode,
  type MotionMode,
  type SidebarSide,
  displaySettings,
  fitSettingsWindow,
  listDisplays,
  onPanelChanged,
  onSettingsChanged,
  setDisplaySettings,
  setKeySize,
  setLayout,
  setKeepMouseOff,
  setMotion,
  setSidebarSide,
  templateChecks,
} from "../adapters/panelApi";

/** Where the panel goes when no display is chosen, with the key size, layout and motion of `settings`. */
function primaryWindow(settings: DisplaySettings): DisplaySettings {
  return { ...settings, monitor: null, fullScreen: false };
}

/** The key sizes, smallest first, as the settings name them. */
const KEY_SIZES: { size: KeySize; label: string }[] = [
  { size: "small", label: "Small" },
  { size: "medium", label: "Medium" },
  { size: "large", label: "Large" },
];

/** The layouts, the default first, as the settings name them, with what `Key size` means in each. */
const LAYOUTS: { layout: LayoutMode; label: string; keySizeHint: string }[] = [
  { layout: "fill", label: "Fill screen", keySizeHint: "The smallest a key can get" },
  { layout: "fixed", label: "Fixed keys", keySizeHint: "The size of every key" },
];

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
 * Asks the settings window for the height of `content`, and asks again each
 * time it changes: more displays, a refusal, another hint. The padding of the
 * window's `main.settings` is counted in. Nothing is asked while there is
 * nothing to show, nor twice for the same height. If the window cannot be
 * sized, it stays as it is.
 */
function useFitWindow(content: RefObject<HTMLElement | null>) {
  useEffect(() => {
    const element = content.current;
    if (element === null || typeof ResizeObserver === "undefined") return;
    let asked = 0;
    const fit = () => {
      const own = element.getBoundingClientRect().height;
      if (own === 0) return;
      const frame = element.closest<HTMLElement>("main.settings");
      const style = frame === null ? null : getComputedStyle(frame);
      const padding = style === null ? 0 : parseFloat(style.paddingTop) + parseFloat(style.paddingBottom);
      const height = Math.ceil(own + padding);
      if (height === asked) return;
      asked = height;
      fitSettingsWindow(height).catch(() => {});
    };
    const observer = new ResizeObserver(fit);
    observer.observe(element);
    return () => observer.disconnect();
  }, [content]);
}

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
 * The display settings: the window on the primary display or one display of
 * the list, and `Full screen` on a chosen one. Every change is sent at once,
 * and what Rust answers is what is shown; a change it refuses shows why, and
 * the saved choice stays. The reason goes when any choice is picked, the
 * checked one included, which sends nothing. A display without a name cannot
 * be saved, so it is disabled. A saved display that is not connected is kept and shown checked
 * but disabled, and `Full screen` does not apply while it is missing.
 * `Keep the mouse off the panel` is never refused, and a line under it says
 * when it acts. `Sidebar side` puts the sidebar on the left or the right;
 * it is never refused either. Both change too from a button of the panel,
 * and the view reads the settings again when they do.
 * `Layout` chooses how the page lays out its keys, `Fill screen` or `Fixed
 * keys`; it is never refused. `Key size` sets the side of the panel's keys,
 * refused in the same way when the template on screen does not fit with it;
 * a line under it says what that side means in the layout chosen, and
 * another how many rows and keys fit the panel with it, as Rust counts them.
 * `Animations` chooses how the panel moves, `Always animate`, `Follow
 * Windows` or `Reduce motion`; it is never refused, and a line under it says
 * what the choice does. `Template check` lists the pairs of the active
 * template's colours that fall short of their contrast, one line each, or
 * says there are none; it is read again with the settings, so a template
 * picked in the tray is checked too, and it only warns. The window is asked
 * for the height of all this, so it opens with everything in view when the
 * display has room for it.
 */
export function SettingsView() {
  const [displays, setDisplays] = useState<Display[] | null>(null);
  const [settings, setSettings] = useState<DisplaySettings | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [checks, setChecks] = useState<ContrastFailure[] | null>(null);
  const content = useRef<HTMLDivElement>(null);
  useFitWindow(content);
  // Without an answer, the template check is not shown.
  const readChecks = useCallback(() => {
    templateChecks().then(setChecks, () => {});
  }, []);
  const read = useCallback(() => {
    displaySettings().then(setSettings, (e: unknown) => setError(String(e)));
    readChecks();
  }, [readChecks]);
  useSettingsChanges(read);

  useEffect(() => {
    Promise.all([listDisplays(), displaySettings()]).then(
      ([list, saved]) => {
        setDisplays(list);
        setSettings(saved);
      },
      (e: unknown) => setError(String(e)),
    );
    readChecks();
  }, [readChecks]);

  /** Shows what Rust saved, or why it refused. */
  const answer = (request: Promise<DisplaySettings>) => {
    request.then(
      (saved) => {
        setSettings(saved);
        setError(null);
      },
      (e: unknown) => setError(String(e)),
    );
  };
  const send = (next: DisplaySettings) => answer(setDisplaySettings(next));
  const sendKeySize = (size: KeySize) => answer(setKeySize(size));
  const sendLayout = (layout: LayoutMode) => answer(setLayout(layout));
  const sendMotion = (motion: MotionMode) => answer(setMotion(motion));
  const sendKeepMouseOff = (on: boolean) => answer(setKeepMouseOff(on));
  const sendSidebarSide = (side: SidebarSide) => answer(setSidebarSide(side));
  /**
   * Any choice picked answers a refusal, the checked one too, which sends
   * nothing; a new change that is refused shows its own reason.
   */
  const dismiss = () => setError(null);

  const missing =
    settings !== null &&
    displays !== null &&
    settings.monitor !== null &&
    !displays.some((display) => display.id === settings.monitor);

  return (
    <div className="settings-view" ref={content}>
      {displays !== null && settings !== null && (
        <>
          <fieldset className="settings-view__group">
            <legend>Display</legend>
            <label className="settings-view__option">
              <input
                type="radio"
                onClick={dismiss}
                name="display"
                checked={settings.monitor === null}
                onChange={() => send(primaryWindow(settings))}
              />
              Window on the primary display
            </label>
            {displays.map((display, index) => (
              <label className="settings-view__option" key={display.id ?? `unnamed-${index}`}>
                <input
                  type="radio"
                  onClick={dismiss}
                  name="display"
                  disabled={display.id === null}
                  checked={display.id !== null && settings.monitor === display.id}
                  onChange={() =>
                    send({ ...settings, monitor: display.id })
                  }
                />
                {display.label}
              </label>
            ))}
            {missing && settings.monitor !== null && (
              <label className="settings-view__option">
                <input type="radio" name="display" disabled checked readOnly />
                {displayName(settings.monitor)} · not connected
              </label>
            )}
          </fieldset>
          <label className="settings-view__option">
            <input
              type="checkbox"
              disabled={settings.monitor === null || missing}
              checked={settings.monitor !== null && settings.fullScreen}
              onChange={(event) =>
                send({ ...settings, fullScreen: event.target.checked })
              }
            />
            Full screen
          </label>
          <label className="settings-view__option">
            <input
              type="checkbox"
              aria-describedby="mouse-hint"
              checked={settings.keepMouseOff}
              onChange={(event) => sendKeepMouseOff(event.target.checked)}
            />
            Keep the mouse off the panel
          </label>
          <span className="settings-view__hint" id="mouse-hint">
            Only while the panel is full screen, on a display that is not the main one
          </span>
          <fieldset className="settings-view__group">
            <legend>Layout</legend>
            {LAYOUTS.map(({ layout, label }) => (
              <label className="settings-view__option" key={layout}>
                <input
                  type="radio"
                  onClick={dismiss}
                  name="layout"
                  checked={settings.layout === layout}
                  onChange={() => sendLayout(layout)}
                />
                {label}
              </label>
            ))}
          </fieldset>
          <fieldset className="settings-view__group">
            <legend>Sidebar side</legend>
            {SIDEBAR_SIDES.map(({ side, label }) => (
              <label className="settings-view__option" key={side}>
                <input
                  type="radio"
                  onClick={dismiss}
                  name="sidebar-side"
                  checked={settings.sidebarSide === side}
                  onChange={() => sendSidebarSide(side)}
                />
                {label}
              </label>
            ))}
          </fieldset>
          <fieldset className="settings-view__group" aria-describedby="key-size-hint fit-hint">
            <legend>Key size</legend>
            {KEY_SIZES.map(({ size, label }) => (
              <label className="settings-view__option" key={size}>
                <input
                  type="radio"
                  onClick={dismiss}
                  name="key-size"
                  checked={settings.keySize === size}
                  onChange={() => sendKeySize(size)}
                />
                {label}
              </label>
            ))}
            <span className="settings-view__hint" id="key-size-hint">
              {LAYOUTS.find(({ layout }) => layout === settings.layout)?.keySizeHint}
            </span>
            <span className="settings-view__hint" id="fit-hint">
              {fitLine(settings.fitRows, settings.fitCols)}
            </span>
          </fieldset>
          <fieldset className="settings-view__group" aria-describedby="motion-hint">
            <legend>Animations</legend>
            {MOTIONS.map(({ motion, label }) => (
              <label className="settings-view__option" key={motion}>
                <input
                  type="radio"
                  onClick={dismiss}
                  name="motion"
                  checked={settings.motion === motion}
                  onChange={() => sendMotion(motion)}
                />
                {label}
              </label>
            ))}
            <span className="settings-view__hint" id="motion-hint">
              {MOTIONS.find(({ motion }) => motion === settings.motion)?.hint}
            </span>
          </fieldset>
        </>
      )}
      {checks !== null && (
        <ContrastProblems heading="Template check" failures={checks} none="No contrast problems" />
      )}
      {error !== null && (
        <p className="settings-view__error" role="alert">
          {error}
        </p>
      )}
    </div>
  );
}
