import { useState } from "react";

import { actionSummary } from "../../actionSummary";
import type { EditButton, EditorImage, EditTemplate, Launcher, WidgetCardDto } from "../../adapters/panelApi";
import { whyAbsent } from "../../buttonAction";
import { useSay } from "../../keyNames";
import { drawingOf } from "../../look";
import { inOrder, placeKey } from "../../store/editorStore";
import { measured } from "../../widgets";
import { WithNames } from "../WithNames";
import { ButtonIcon } from "./ButtonIcon";
import { calledAs } from "./EditorPanel";

export interface ButtonListProps {
  template: EditTemplate;
  images: Record<string, EditorImage>;
  /** What a button can open. */
  launchers: Launcher[];
  /** The template as it is saved, when `template` may have changes. */
  saved?: EditTemplate | null;
  /** The page whose buttons are listed, by its `placeKey`, while nothing is looked for. */
  page: string;
  chosen: string | null;
  /** The button with something wrong, by its id. */
  faulty?: string | null;
  onChoose: (id: string) => void;
  /** The widgets there are. */
  widgets?: WidgetCardDto[];
}

/**
 * The buttons of the page shown and of the sidebar, each with what it does, and a search that looks for a
 * name or a key in every page.
 */
export function ButtonList({ template, images, launchers, saved, page, chosen, faulty = null, onChoose, widgets = [] }: ButtonListProps) {
  const say = useSay();
  const [looked, setLooked] = useState("");
  const wanted = looked.trim().toLowerCase();

  /** What its widget measures, and what it does: a line for each gesture it has. */
  const does = (button: EditButton): string[] => {
    const { tap, longPress, doubleTap } = button;
    const measures = measured(button, widgets);
    return [
      ...(measures === null ? [] : [measures]),
      // One with a widget may do nothing with a tap.
      ...(measures !== null && tap === null ? [] : [actionSummary(tap, template, say)]),
      ...(longPress === null ? [] : [say.longPress(actionSummary(longPress, template, say))]),
      ...(doubleTap === null ? [] : [say.doubleTap(actionSummary(doubleTap, template, say))]),
    ];
  };
  const isListed = (button: EditButton) => {
    const place = placeKey(button.place);
    if (wanted === "") return place === page || place === "sidebar";
    return [calledAs(button, say), ...does(button)].some((text) => text.toLowerCase().includes(wanted));
  };
  const listed = inOrder(template).filter(isListed);
  return (
    <>
      <input
        type="search"
        className="editor__search"
        aria-label={say.search}
        placeholder={say.search}
        value={looked}
        onChange={(event) => setLooked(event.target.value)}
      />
      <ul className="editor-list" aria-label={say.list}>
        {listed.map((button) => {
          const absent = whyAbsent(button, launchers, say, saved);
          const name = calledAs(button, say);
          return (
          <li key={button.id}>
            <button
              type="button"
              className="editor-list__button"
              aria-pressed={button.id === chosen}
              data-problem={button.id === faulty || undefined}
              data-absent={absent !== null || undefined}
              onClick={() => onChoose(button.id)}
            >
              <span className="editor-list__icon">
                <ButtonIcon image={drawingOf(images, button.look)} />
              </span>
              {/* Without a name of the user, it is called with words of Plinth. */}
              <span className="editor-list__name" data-whole={(button.label.trim() === "" && name !== button.id) || undefined} title={name}>
                {name}
              </span>{" "}
              <span className="editor-list__does">
                {does(button).map((line) => (
                  <span key={line}>{line}</span>
                ))}
                {absent !== null && (
                  <span data-whole>
                    <WithNames text={absent} />
                  </span>
                )}
              </span>
            </button>
          </li>
          );
        })}
      </ul>
      {listed.length === 0 && <p className="editor__hint">{say.noneFound}</p>}
    </>
  );
}
