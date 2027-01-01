import { useTexts } from "../texts";

/** The sections of the settings window, as its menu names them. */
export type SettingsSection = "panel" | "library" | "buttons" | "applications" | "plugins";

const SECTIONS: SettingsSection[] = ["panel", "library", "buttons", "applications", "plugins"];

/** What the settings window shows under the template: one section at a time. `without` leaves some out. */
export function SettingsMenu(props: {
  section: SettingsSection;
  without?: SettingsSection[];
  onPick: (section: SettingsSection) => void;
}) {
  const { settings } = useTexts();
  return (
    <nav className="settings-window__menu" aria-label={settings.sections}>
      {SECTIONS.filter((section) => !props.without?.includes(section)).map((section) => (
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
