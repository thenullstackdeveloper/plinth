import { useTexts } from "../texts";

/** The sections of the settings window, as its menu names them. */
export type SettingsSection = "panel" | "applications";

const SECTIONS: SettingsSection[] = ["panel", "applications"];

/** What the settings window shows under the template: one section at a time. */
export function SettingsMenu(props: { section: SettingsSection; onPick: (section: SettingsSection) => void }) {
  const { settings } = useTexts();
  return (
    <nav className="settings-window__menu" aria-label={settings.sections}>
      {SECTIONS.map((section) => (
        <button
          key={section}
          type="button"
          className="settings-window__menu-item"
          aria-current={section === props.section ? "page" : undefined}
          onClick={() => props.onPick(section)}
        >
          {settings[section]}
        </button>
      ))}
    </nav>
  );
}
