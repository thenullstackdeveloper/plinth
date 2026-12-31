import { useId } from "react";

import type { EditTheme, ThemeSample } from "../../adapters/panelApi";
import { themeOf } from "../../store/editorStore";
import { useTexts } from "../../texts";
import { ThemeChoice } from "./ThemeChoice";

export interface TemplateCardProps {
  theme: EditTheme;
  /** Every theme it can be on. */
  themes: ThemeSample[];
  /** Whether it can only be looked at. */
  readOnly: boolean;
  onTheme: (base: string) => void;
  /** None of its own values any more. */
  onDropOwn: () => void;
}

/** What there is to change of the whole template: its theme, and the values it has over it. */
export function TemplateCard({ theme, themes, readOnly, onTheme, onDropOwn }: TemplateCardProps) {
  const { editor: say } = useTexts();
  const id = useId();
  return (
    <div className="page-card">
      <b>{say.theme}</b>
      <ThemeChoice themes={themes} chosen={themeOf({ theme })} disabled={readOnly} onChoose={onTheme} />
      {theme.own > 0 && (
        <>
          <p id={id} className="editor__hint">
            {say.ownValues(theme.own)}
          </p>
          <button type="button" className="settings-window__button" aria-describedby={id} disabled={readOnly} onClick={onDropOwn}>
            {say.dropOwnValues}
          </button>
        </>
      )}
    </div>
  );
}
