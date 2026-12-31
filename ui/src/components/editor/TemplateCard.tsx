import { useId, useLayoutEffect, useRef, useState } from "react";

import type { EditorImage, EditTheme, Picture, ThemeSample } from "../../adapters/panelApi";
import { drawingOfPicked, newPicture, pictureKey } from "../../look";
import { themeOf } from "../../store/editorStore";
import { useTexts } from "../../texts";
import { BackgroundRow } from "./BackgroundChoice";
import { usePick, usePickedAmong } from "./PictureField";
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
  const chosen = usePickedAmong([panelBackground, background]);
  /**
   * Where the one that was pressed is now; none, if there was nothing behind the panel then. Taken away it is what it was,
   * by its key: it can come back, and what is in its place meanwhile is another one.
   */
  const asked = useRef<"panel" | "pages" | "none" | { gone: string }>("none");
  const keys = { panel: panelBackground && pictureKey(panelBackground), pages: background && pictureKey(background) };
  const before = useRef(keys);
  // Taken to the other place, it is still the same one; saved, it is too, where it was.
  useLayoutEffect(() => {
    const was = asked.current;
    if (typeof was === "object") {
      asked.current = (["panel", "pages"] as const).find((where) => keys[where] === was.gone) ?? was;
    } else if (was !== "none" && keys[was] === null && before.current[was] !== null) {
      const other = was === "panel" ? "pages" : "panel";
      const isMoved = keys[other] === before.current[was] && before.current[other] === null;
      asked.current = isMoved ? other : { gone: before.current[was] };
    }
    before.current = keys;
  }, [keys.panel, keys.pages]);
  // A row may be of the other one, or gone, by the time the picture is read: it takes the place of the one that was pressed.
  const { pick, refused, forget } = usePick(
    "background",
    (picked) => {
      const picture = newPicture(picked);
      const where = typeof asked.current === "object" || asked.current === "none" ? next : asked.current;
      chosen.add(picked);
      onPicture(pictureKey(picture), drawingOfPicked(picked));
      setNext(where);
      onBackground(where, picture);
    },
    () => typeof asked.current !== "object" && (asked.current === "none" ? there.length === 0 : behind[asked.current] !== null),
  );
  const isAsked = (where: "panel" | "pages") => asked.current === (behind[where] === null ? "none" : where);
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
        <BackgroundRow
          key={at}
          picture={behind[where]}
          images={images}
          readOnly={readOnly}
          where={where}
          onWhere={isOnly ? (to) => (there.length === 0 ? setNext(to) : onMoveBackground(to)) : undefined}
          picked={chosen.of(behind[where])}
          refused={isAsked(where) ? refused : null}
          onPick={() => {
            asked.current = behind[where] === null ? "none" : where;
            void pick();
          }}
          onRemove={() => {
            if (isAsked(where)) forget();
            setNext(where);
            onBackground(where, null);
          }}
        />
      ))}
    </div>
  );
}
