import { actionSummary } from "../../actionSummary";
import type { EditButton, EditorImage, EditPlace, EditTemplate, Launcher } from "../../adapters/panelApi";
import { whyAbsent } from "../../buttonAction";
import { type Say, useSay } from "../../keyNames";
import { freeCells } from "../../buttonPlaces";
import { placeKey } from "../../store/editorStore";
import { ButtonIcon } from "./ButtonIcon";

export interface EditorPanelProps {
  template: EditTemplate;
  images: EditorImage[];
  /** What a button can open. */
  launchers: Launcher[];
  /** The template as it is saved, when `template` may have changes. */
  saved?: EditTemplate | null;
  /** The page shown, by its `placeKey`. */
  page: string;
  /** The button chosen, by its id. */
  chosen: string | null;
  onChoose: (id: string) => void;
  /** The most buttons the sidebar can have. */
  maxSidebar?: number;
  /** A free cell was pressed, to put a button there. Without it, they are only gaps. */
  onAdd?: (place: EditPlace, row: number, col: number) => void;
}

/** What a button is called: its label; without one its id, or that it is new. */
export function calledAs({ label, id, shows }: EditButton, say: Say): string {
  if (label.trim() !== "") return label;
  return !shows && /^button_\d+$/.test(id) ? say.newButton : id;
}

/**
 * A page of the panel in small, with its sidebar, to choose a button of it. It is not the panel: choosing
 * one presses nothing and moves nothing. A dot marks those that do something else with a long press or a
 * double tap.
 */
export function EditorPanel(props: EditorPanelProps) {
  const { template, images, launchers, saved, page, chosen, onChoose, maxSidebar = 0, onAdd } = props;
  const say = useSay();
  const shown = template.pages.find(({ place }) => placeKey(place) === page);
  const on = (key: string) => template.buttons.filter(({ place }) => placeKey(place) === key);
  const sidebar = on("sidebar");
  const lastSlot = Math.max(0, ...sidebar.map(({ row }) => row + 1));
  const hasSlot = onAdd !== undefined && sidebar.length < maxSidebar;
  const slots = Math.max(1, lastSlot + (hasSlot && sidebar.length === lastSlot ? 1 : 0));
  const freeSlot = Array.from({ length: slots }, (_, row) => row).find((row) => !sidebar.some((one) => one.row === row));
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
        aria-label={calledAs(button, say)}
        title={does.join("\n")}
        aria-pressed={button.id === chosen}
        data-more={button.longPress !== null || button.doubleTap !== null || undefined}
        data-absent={whyAbsent(button, launchers, say, saved) !== null || undefined}
        onClick={() => onChoose(button.id)}
      >
        {image === undefined ? <span className="editor-panel__name">{calledAs(button, say)}</span> : <ButtonIcon image={image} />}
      </button>
    );
  };

  const gap = (place: EditPlace, row: number, col: number) => (
    <button
      key={`${row}/${col}`}
      type="button"
      className="editor-panel__gap"
      style={{ gridArea: `${row + 1} / ${col + 1}` }}
      aria-label={say.addHere}
      title={say.addHere}
      onClick={() => onAdd?.(place, row, col)}
    >
      +
    </button>
  );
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
        {onAdd !== undefined && shown !== undefined && freeCells(template, shown).map(([row, col]) => gap(shown.place, row, col))}
      </div>
      <div className="editor-panel__sidebar" style={{ gridTemplateRows: `repeat(${slots}, minmax(0, 1fr))` }}>
        {sidebar.map((button) => drawn({ ...button, col: 0 }))}
        {hasSlot && freeSlot !== undefined && gap({ kind: "sidebar" }, freeSlot, 0)}
      </div>
    </div>
  );
}
