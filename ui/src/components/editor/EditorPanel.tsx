import { actionSummary } from "../../actionSummary";
import type { EditButton, EditorImage, EditTemplate } from "../../adapters/panelApi";
import { placeKey } from "../../store/editorStore";
import { useTexts } from "../../texts";
import { ButtonIcon } from "./ButtonIcon";

export interface EditorPanelProps {
  template: EditTemplate;
  images: EditorImage[];
  /** The page shown, by its `placeKey`. */
  page: string;
  /** The button chosen, by its id. */
  chosen: string | null;
  onChoose: (id: string) => void;
}

/** What a button is called: its label, or its id without one. */
export const calledAs = ({ label, id }: EditButton): string => (label.trim() === "" ? id : label);

/**
 * A page of the panel in small, with its sidebar, to choose a button of it. It is not the panel: choosing
 * one presses nothing and moves nothing. A dot marks those that do something else with a long press or a
 * double tap.
 */
export function EditorPanel({ template, images, page, chosen, onChoose }: EditorPanelProps) {
  const { editor: say } = useTexts();
  const shown = template.pages.find(({ place }) => placeKey(place) === page);
  const on = (key: string) => template.buttons.filter(({ place }) => placeKey(place) === key);
  const sidebar = on("sidebar");
  const slots = Math.max(1, ...sidebar.map(({ row }) => row + 1));
  const rows = shown?.rows ?? 1;
  const cols = shown?.cols ?? 1;

  const drawn = (button: EditButton) => {
    const does = [
      actionSummary(button.tap, template, say),
      button.longPress && say.longPress(actionSummary(button.longPress, template, say)),
      button.doubleTap && say.doubleTap(actionSummary(button.doubleTap, template, say)),
    ].filter(Boolean);
    const image = button.icon === null ? undefined : images[button.icon];
    return (
      <button
        key={button.id}
        type="button"
        className="editor-panel__button"
        style={{
          gridArea: `${button.row + 1} / ${button.col + 1} / span ${button.rowSpan} / span ${button.colSpan}`,
        }}
        aria-label={calledAs(button)}
        title={does.join("\n")}
        aria-pressed={button.id === chosen}
        data-more={button.longPress !== null || button.doubleTap !== null || undefined}
        data-absent={button.onPanel.kind !== "shown" || undefined}
        onClick={() => onChoose(button.id)}
      >
        {image === undefined ? <span className="editor-panel__name">{calledAs(button)}</span> : <ButtonIcon image={image} />}
      </button>
    );
  };

  return (
    <div className="editor-panel" role="group" aria-label={say.panel} data-dense={rows > 4 || cols > 10 || undefined}>
      <div
        className="editor-panel__page"
        style={{
          gridTemplateRows: `repeat(${rows}, minmax(0, 1fr))`,
          gridTemplateColumns: `repeat(${cols}, minmax(0, 1fr))`,
        }}
      >
        {on(page).map(drawn)}
      </div>
      <div className="editor-panel__sidebar" style={{ gridTemplateRows: `repeat(${slots}, minmax(0, 1fr))` }}>
        {sidebar.map((button) => drawn({ ...button, col: 0 }))}
      </div>
    </div>
  );
}
