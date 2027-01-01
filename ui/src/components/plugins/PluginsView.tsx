import { useCallback, useEffect, useRef, useState } from "react";

import {
  listPlugins,
  onPanelChanged,
  onSettingsChanged,
  type PluginDto,
  type PluginValue,
  type Reason,
  reasonOf,
  setPluginOn,
  setPluginSetting,
} from "../../adapters/panelApi";
import { subscription } from "../../subscription";
import { useTexts } from "../../texts";
import { PluginPage } from "./PluginPage";

/** A number the user has just given, which is shown before Rust answers. */
type Given = { plugin: string; setting: string; value: PluginValue };

/** `plugins` with what was `given` last in its place. */
function withGiven(plugins: PluginDto[], given: Given | null): PluginDto[] {
  if (given === null) return plugins;
  return plugins.map((plugin) => {
    if (plugin.id !== given.plugin) return plugin;
    return { ...plugin, settings: plugin.settings.map((one) => (one.id === given.setting ? { ...one, value: given.value } : one)) };
  });
}

/**
 * What Rust says of the plugins, read again each time the panel or its template changes. Each change is sent at once, and what
 * is shown is what the last of them was answered, however late the others come: until then, the number it gives. One that is
 * refused goes to `onError`, and they are read again, which is as they were.
 */
function usePlugins(onError: (reason: Reason | null) => void) {
  const [plugins, setPlugins] = useState<PluginDto[] | null>(null);
  const [given, setGiven] = useState<Given | null>(null);
  /** The last thing that was asked for, and the changes with no answer yet. */
  const asked = useRef(0);
  const changing = useRef(0);
  const isLate = useRef(false);

  const read = useCallback(() => {
    // What is read now may be from before them: once they are answered.
    isLate.current = changing.current > 0;
    if (isLate.current) return;
    const turn = ++asked.current;
    listPlugins().then(
      (now) => {
        if (turn !== asked.current) return;
        setPlugins(now);
        setGiven(null);
      },
      (e: unknown) => {
        if (turn === asked.current) onError(reasonOf(e));
      },
    );
  }, [onError]);
  useEffect(read, [read]);
  useEffect(() => {
    const stops = [subscription(onPanelChanged(read)), subscription(onSettingsChanged(read))];
    return () => stops.forEach((stop) => stop());
  }, [read]);

  const change = (request: Promise<PluginDto[]>, next: Given | null) => {
    const turn = ++asked.current;
    changing.current += 1;
    setGiven(next);
    onError(null);
    request
      .then(
        (now) => {
          if (turn !== asked.current) return;
          setPlugins(now);
          setGiven(null);
        },
        (e: unknown) => {
          onError(reasonOf(e));
          if (turn === asked.current) isLate.current = true;
        },
      )
      .finally(() => {
        changing.current -= 1;
        if (changing.current === 0 && isLate.current) read();
      });
  };
  return { plugins: plugins && withGiven(plugins, given), change };
}

/** The plugins Plinth has, one under another: each with its switch, its settings and the templates that use it. */
export function PluginsView({ onError }: { onError: (reason: Reason | null) => void }) {
  const { settings, plugins: texts } = useTexts();
  const { plugins, change } = usePlugins(onError);
  return (
    <section className="plugins" aria-label={settings.plugins}>
      {plugins?.length === 0 && <p className="settings-window__hints">{texts.none}</p>}
      {plugins?.map((plugin) => (
        <PluginPage
          key={plugin.id}
          plugin={plugin}
          onTurn={(on) => change(setPluginOn(plugin.id, on), null)}
          onChange={(setting, value, keep) =>
            change(setPluginSetting(plugin.id, setting, value, keep), value === null ? null : { plugin: plugin.id, setting, value })
          }
        />
      ))}
    </section>
  );
}
