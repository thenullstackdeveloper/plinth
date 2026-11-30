import { useEffect, useState } from "react";

import {
  type Display,
  type DisplaySettings,
  displaySettings,
  listDisplays,
  setDisplaySettings,
} from "../adapters/panelApi";

/** Where the panel goes when no display is chosen. */
const PRIMARY_WINDOW: DisplaySettings = { monitor: null, fullScreen: false };

/** `\\.\DISPLAY6` as the settings name it: `DISPLAY6`. */
function displayName(id: string): string {
  return id.replace(/^\\\\\.\\/, "");
}

/**
 * The display settings: the window on the primary display or one display of
 * the list, and `Full screen` on a chosen one. Every change is sent at once,
 * and what Rust answers is what is shown; a change it refuses shows why, and
 * the saved choice stays. A display without a name cannot be saved, so it is
 * disabled. A saved display that is not connected is kept and shown checked
 * but disabled, and `Full screen` does not apply while it is missing.
 */
export function SettingsView() {
  const [displays, setDisplays] = useState<Display[] | null>(null);
  const [settings, setSettings] = useState<DisplaySettings | null>(null);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    Promise.all([listDisplays(), displaySettings()]).then(
      ([list, saved]) => {
        setDisplays(list);
        setSettings(saved);
      },
      (e: unknown) => setError(String(e)),
    );
  }, []);

  const send = (next: DisplaySettings) => {
    setDisplaySettings(next).then(
      (saved) => {
        setSettings(saved);
        setError(null);
      },
      (e: unknown) => setError(String(e)),
    );
  };

  const missing =
    settings !== null &&
    displays !== null &&
    settings.monitor !== null &&
    !displays.some((display) => display.id === settings.monitor);

  return (
    <div className="settings-view">
      {displays !== null && settings !== null && (
        <>
          <fieldset className="settings-view__group">
            <legend>Display</legend>
            <label className="settings-view__option">
              <input
                type="radio"
                name="display"
                checked={settings.monitor === null}
                onChange={() => send(PRIMARY_WINDOW)}
              />
              Window on the primary display
            </label>
            {displays.map((display, index) => (
              <label className="settings-view__option" key={display.id ?? `unnamed-${index}`}>
                <input
                  type="radio"
                  name="display"
                  disabled={display.id === null}
                  checked={display.id !== null && settings.monitor === display.id}
                  onChange={() => send({ monitor: display.id, fullScreen: settings.fullScreen })}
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
              onChange={(event) => send({ monitor: settings.monitor, fullScreen: event.target.checked })}
            />
            Full screen
          </label>
        </>
      )}
      {error !== null && (
        <p className="settings-view__error" role="alert">
          {error}
        </p>
      )}
    </div>
  );
}
