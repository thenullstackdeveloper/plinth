import { useId } from "react";

import type { PluginDto, PluginSetting, PluginValue } from "../../adapters/panelApi";
import { useTexts } from "../../texts";
import { SettingRow } from "./SettingRow";

/** What the page of a plugin shows and asks for. */
interface PluginPageProps {
  plugin: PluginDto;
  onTurn: (on: boolean) => void;
  /** As `SettingRow` asks for it, of the setting `id`. */
  onChange: (id: string, value: PluginValue | null, keep: boolean) => void;
}

/** How little and how much `setting` can be beside the others: one that is `below` another stops before it, and the other after it. */
function limitsOf(setting: PluginSetting, all: PluginSetting[]): { min: number; max: number } {
  const over = all.filter(({ id }) => id === setting.below).map(({ value }) => Number(value) - 1);
  const under = all.filter(({ below }) => below === setting.id).map(({ value }) => Number(value) + 1);
  return { min: Math.max(setting.min ?? -Infinity, ...under), max: Math.min(setting.max ?? Infinity, ...over) };
}

/**
 * A plugin: what it is, whether it is on, and why not if it stopped by itself; why what was chosen of it is not here, if it
 * could not be read; its settings, and the templates that use it.
 */
export function PluginPage({ plugin, onTurn, onChange }: PluginPageProps) {
  const { plugins: texts } = useTexts();
  const name = useId();
  const { settings, usedBy, stopped, unread } = plugin;
  return (
    <article className="plugin" aria-labelledby={name}>
      <header className="plugin__head">
        <h2 id={name} className="plugin__name">
          {plugin.name}
        </h2>
        <span className="plugin__version">
          {plugin.builtIn && `${texts.byPlinth} · `}
          {plugin.version}
        </span>
        <label className="plugin__on">
          {plugin.on ? texts.on : texts.off}
          <input
            className="settings-window__switch"
            type="checkbox"
            // What it turns on: whether it is, the check box says it.
            aria-labelledby={name}
            checked={plugin.on}
            onChange={(event) => onTurn(event.target.checked)}
          />
        </label>
      </header>
      <p className="plugin__what">{plugin.description}</p>
      {/* Always there: a screen reader says what comes to it, and not one that comes with it. */}
      <p className="plugin__stopped" role="status">
        {stopped !== null && (
          <>
            {texts.turnedOff} <span>{stopped}</span> {texts.tryAgain}
          </>
        )}
      </p>
      <p className="plugin__unread" role="status">
        {unread !== undefined && (
          <>
            <span>{unread}</span> {texts.unread}
          </>
        )}
      </p>
      {settings.length > 0 && (
        <section className="plugin__part">
          <div className="plugin__settings">
            {settings.map((setting) => (
              <SettingRow
                key={setting.id}
                setting={setting}
                limits={limitsOf(setting, settings)}
                onChange={(value, keep) => onChange(setting.id, value, keep)}
              />
            ))}
          </div>
          <p className="plugin__note">{texts.note}</p>
        </section>
      )}
      <p className="plugin__part plugin__used">{usedBy.length > 0 ? texts.usedBy(usedBy) : texts.unused}</p>
    </article>
  );
}
