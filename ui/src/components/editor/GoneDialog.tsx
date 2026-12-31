import { useLayoutEffect, useRef } from "react";

import type { EditPlace, EditTemplate } from "../../adapters/panelApi";
import type { Gone, Leaving, Target } from "../../pagePlaces";
import { folderPath, pageTabs, placeKey } from "../../store/editorStore";
import { useTexts } from "../../texts";
import { WithNames } from "../WithNames";
import { calledAs } from "./EditorPanel";
import { Question } from "./UnsavedDialog";

export interface GoneDialogProps {
  /** The template as it is, with what goes. */
  template: EditTemplate;
  target: Target;
  /** What goes with it. */
  leaving: Leaving;
  onDelete: () => void;
  /** Nothing goes: the button, or Escape. */
  onClose: () => void;
}

/** Whether to delete a page or a folder, and all that goes with it. Nothing else can be used meanwhile. */
export function GoneDialog({ template, target, leaving, onDelete, onClose }: GoneDialogProps) {
  const { editor: say, library } = useTexts();
  const cancel = useRef<HTMLButtonElement>(null);
  // Enter, pressed without reading, deletes nothing.
  useLayoutEffect(() => cancel.current?.focus(), []);

  const says: Record<Gone["what"], (button: string, where: string) => string> = {
    all: say.goesButton,
    longPress: say.goesLongPress,
    doubleTap: say.goesDoubleTap,
    step: say.goesStep,
  };
  const tabs = new Map(pageTabs(template, say.folderWithoutName).map(({ key, name }) => [key, name]));
  const tabOf = (place: EditPlace) => tabs.get(placeKey(place)) ?? "";
  const where = (place: EditPlace) => (place.kind === "sidebar" ? say.onSidebar : say.onPage(tabOf(place)));
  /** Alone in its line, a page without a name is not only a number. */
  const called = (place: EditPlace) => {
    if (place.kind === "sidebar") return "";
    const deck = template.pages.filter((page) => page.place.kind === "page" && page.place.folder === place.folder);
    const at = deck.findIndex((page) => placeKey(page.place) === placeKey(place));
    if (deck[at]?.name != null) return tabOf(place);
    const number = say.pageNumber(at + 1);
    return place.folder === null ? number : `${folderPath(template, place.folder, say.folderWithoutName)} › ${number}`;
  };
  const stay = new Set(leaving.template.pages.map(({ place }) => placeKey(place)));
  const pages = template.pages.filter(({ place }) => !stay.has(placeKey(place)));
  const title = "page" in target ? say.deletePageAsk(tabOf(target.page)) : say.deleteFolderAsk(folderPath(template, target.folder, say.folderWithoutName));
  return (
    <Question className="unsaved-dialog gone-dialog" title={<WithNames text={title} />} onCancel={onClose}>
      <div className="gone-dialog__list" tabIndex={0}>
        <ul>
          {pages.map(({ place }) => (
            <li key={placeKey(place)}>
              <WithNames text={`\`${called(place)}\` · `} />
              {say.buttonsOn(leaving.buttons.filter((button) => placeKey(button.place) === placeKey(place)).length)}
            </li>
          ))}
        </ul>
        {leaving.links.length > 0 && (
          <>
            <p>{say.goesToo}</p>
            <ul>
              {leaving.links.map(({ button, what }, index) => (
                // The same button can be there more than once.
                <li key={`${button.id} ${index}`}>
                  <WithNames text={says[what](calledAs(button, say), where(button.place))} />
                </li>
              ))}
            </ul>
          </>
        )}
      </div>
      <p className="gone-dialog__undo">{say.canUndo}</p>
      <div className="settings-window__buttons">
        <button ref={cancel} type="button" className="settings-window__button" onClick={onClose}>
          {say.cancel}
        </button>
        <button type="button" className="settings-window__button gone-dialog__yes" onClick={onDelete}>
          {library.delete}
        </button>
      </div>
    </Question>
  );
}
