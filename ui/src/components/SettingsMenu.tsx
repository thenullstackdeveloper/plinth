/** The sections of the settings window, as its menu names them. */
export type SettingsSection = "panel" | "applications";

const SECTIONS: { section: SettingsSection; label: string }[] = [
  { section: "panel", label: "Panel" },
  { section: "applications", label: "Applications" },
];

/** What the settings window shows under the template: one section at a time. */
export function SettingsMenu(props: { section: SettingsSection; onPick: (section: SettingsSection) => void }) {
  return (
    <nav className="settings-window__menu" aria-label="Sections">
      {SECTIONS.map(({ section, label }) => (
        <button
          key={section}
          type="button"
          className="settings-window__menu-item"
          aria-current={section === props.section ? "page" : undefined}
          onClick={() => props.onPick(section)}
        >
          {label}
        </button>
      ))}
    </nav>
  );
}
