import { useId, useState } from "react";

import type { EditorImage, EditTheme, Picture, ThemeSample } from "../../adapters/panelApi";
import { themeOf } from "../../store/editorStore";
import { useTexts } from "../../texts";
import { BackgroundField } from "./BackgroundChoice";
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
  /** The picture behind the whole panel. */
  panelBackground?: Picture | null;
  /** The one behind the pages without one of their own. */
  background?: Picture | null;
  /** The images there are, by their `pictureKey`. */
  images?: Record<string, EditorImage>;
  /** Another picture there, or none. */
  onBackground?: (of: "panel" | "pages", picture: Picture | null) => void;
  /** The only one there is goes there. */
  onMoveBackground?: (to: "panel" | "pages") => void;
  /** The drawing of a picture that was just chosen, by its `pictureKey`. */
  onPicture?: (key: string, image: EditorImage) => void;
}

/** What there is to change of the whole template: its theme, the values it has over it, and what is behind the panel. */
export function TemplateCard({
  theme,
  themes,
  readOnly,
  onTheme,
  onDropOwn,
  panelBackground = null,
  background = null,
  images = {},
  onBackground = () => {},
  onMoveBackground = () => {},
  onPicture = () => {},
}: TemplateCardProps) {
  const { editor: say } = useTexts();
  const id = useId();
  /** Where the next one goes, while there is none. */
  const [next, setNext] = useState<"panel" | "pages">("panel");
  const behind = { panel: panelBackground, pages: background };
  const there = (["panel", "pages"] as const).filter((where) => behind[where] !== null);
  const isOnly = there.length < 2;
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
      {(there.length === 0 ? [next] : there).map((where, at) => (
        // By its place: the only one is the same row wherever it goes.
        <BackgroundField
          key={at}
          picture={behind[where]}
          images={images}
          readOnly={readOnly}
          where={where}
          onWhere={isOnly ? (to) => (there.length === 0 ? setNext(to) : onMoveBackground(to)) : undefined}
          onBackground={(picture) => {
            setNext(where);
            onBackground(where, picture);
          }}
          onPicture={onPicture}
        />
      ))}
    </div>
  );
}
