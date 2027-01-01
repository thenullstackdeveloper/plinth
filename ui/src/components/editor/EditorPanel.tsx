import { type CSSProperties, useMemo, useRef } from "react";

import { actionSummary } from "../../actionSummary";
import type { EditButton, EditorImage, EditPlace, EditTemplate, Launcher, LooksDto, Picture, WidgetCardDto } from "../../adapters/panelApi";
import { whyAbsent } from "../../buttonAction";
import { shownFace } from "../../buttonStates";
import { type Say, useSay } from "../../keyNames";
import { freeCells, resized, type Size, type Spot } from "../../buttonPlaces";
import { safeImageSrc } from "../../image";
import { isQuit, lookOf, pictureKey } from "../../look";
import { usePointerDrag } from "../../pointerDrag";
import { placeKey } from "../../store/editorStore";
import { drawingsOf, glassOf, measured } from "../../widgets";
import { WidgetCell } from "../WidgetCell";
import { ButtonIcon } from "./ButtonIcon";

const NO_WIDGETS: WidgetCardDto[] = [];

export interface EditorPanelProps {
  template: EditTemplate;
  images: Record<string, EditorImage>;
  /** How its buttons look; until it is known, as the window. */
  looks?: LooksDto | null;
  /** Whether how a button looks is still to come: what is seen is what it was before. */
  isPending?: (button: EditButton) => boolean;
  /** The button whose colour when it is touched is being chosen, by its id. */
  pressed?: string | null;
  /** What a button can open. */
  launchers: Launcher[];
  /** The template as it is saved, when `template` may have changes. */
  saved?: EditTemplate | null;
  /** The page shown, by its `placeKey`. */
  page: string;
  /** The size of the real panel, in its own pixels. */
  real?: { width: number; height: number };
  /** The button chosen, by its id. */
  chosen: string | null;
  /** The state the one chosen is seen in, or null for the button itself. */
  face?: number | null;
  onChoose: (id: string) => void;
  /** The most buttons the sidebar can have. */
  maxSidebar?: number;
  /** The widgets there are, with their drawings. */
  widgets?: WidgetCardDto[];
  /** The cell a button is dragged over, by its `spotKey`, and whether it fits there. */
  over?: { spot: string; fits: boolean } | null;
  /** The button that is dragged, by its id. */
  dragged?: string | null;
  /** Ctrl and an arrow were pressed on a button: how many rows and columns further it goes. */
  onNudge?: (button: EditButton, rows: number, cols: number) => void;
  /** The button is to be of another size, by its corner or with Ctrl, Shift and an arrow. */
  onSize?: (button: EditButton, size: Size) => void;
  /** A free cell was pressed, to put a button there. Without it, they are only gaps. */
  onAdd?: (place: EditPlace, row: number, col: number) => void;
}

/** What a button is called: its label; without one its id, or that it is new. */
export function calledAs({ label, id, shows, tap, widget }: EditButton, say: Say): string {
  if (label.trim() !== "") return label;
  if (say.quitWord !== undefined && isQuit(tap)) return say.quitWord;
  return (!shows || widget != null) && /^button_\d+$/.test(id) ? say.newButton : id;
}

const ARROWS: Record<string, [rows: number, cols: number]> = {
  ArrowUp: [-1, 0],
  ArrowDown: [1, 0],
  ArrowLeft: [0, -1],
  ArrowRight: [0, 1],
};

/** The panel in its window: `panel_window_spec` in crates/plinth-tauri/src/window.rs. */
const WINDOW = { width: 900, height: 300 };
/** The token of how large the names are at least on the panel, and what it is without it, in its pixels. */
const LABEL_SIZE = "--plinth-font-label-size";
const LABEL = 16;

/** The least a cell measures, of the page and of the sidebar, for it to be easily pressed. */
const LEAST_CELL = 24;
/** The width of the sidebar, as `panel.css` has it: at least this, or this part of the small panel. */
const SIDEBAR = { least: 28, part: 0.05 };
type Grid = { rows: number; cols: number };

/** Whether a page has so many cells that what is between them, and in them, is less. */
const isDensePage = ({ rows, cols }: Grid): boolean => rows > 4 || cols > 10;

/** The least the small panel measures for a page of `grid`, beside `slots` of the sidebar, in pixels. */
export function leastSize(grid: Grid, slots: number): { width: number; height: number } {
  const gap = isDensePage(grid) ? 2 : 4;
  const around = 2 * gap + 2;
  const cells = (count: number) => count * LEAST_CELL + (count - 1) * gap;
  const page = cells(grid.cols) + gap + around;
  return { width: Math.ceil(Math.max(page + SIDEBAR.least, (page + 2) / (1 - SIDEBAR.part))), height: cells(Math.max(grid.rows, slots)) + around };
}

/** How far into a cell the corner goes to take it, as a part of the cell: it starts beside the next one. */
const INTO = 0.25;

/** A cell as a text, to find it under the pointer. */
export const spotKey = ({ place, row, col }: Spot): string => JSON.stringify([place, row, col]);

/** The cell `spotKey` wrote. */
export function spotOf(key: string): Spot {
  const [place, row, col] = JSON.parse(key) as [EditPlace, number, number];
  return { place, row, col };
}

/**
 * A page of the panel in small, with its sidebar, to choose a button of it. It is not the panel: choosing
 * one presses nothing and moves nothing. A dot marks those that do something else with a long press or a
 * double tap.
 */
export function EditorPanel(props: EditorPanelProps) {
  const { template, images, launchers, saved, page, real = WINDOW, chosen, onChoose, maxSidebar = 0, over = null, dragged = null, onNudge, onSize, onAdd } = props;
  const { looks = null, isPending, pressed = null, face: chosenFace = null, widgets = NO_WIDGETS } = props;
  const say = useSay();
  const shown = template.pages.find(({ place }) => placeKey(place) === page);
  const drawings = useMemo(() => drawingsOf(widgets), [widgets]);
  const on = (key: string) => template.buttons.filter(({ place }) => placeKey(place) === key);
  const sidebar = on("sidebar");
  const lastSlot = Math.max(0, ...sidebar.map(({ row }) => row + 1));
  const hasSlot = onAdd !== undefined && sidebar.length < maxSidebar;
  const slots = Math.max(1, lastSlot + (hasSlot && sidebar.length === lastSlot ? 1 : 0));
  const freeSlot = Array.from({ length: slots }, (_, row) => row).find((row) => !sidebar.some((one) => one.row === row));
  const rows = shown?.rows ?? 1;
  const cols = shown?.cols ?? 1;
  const isDense = isDensePage({ rows, cols });
  const least = leastSize({ rows, cols }, slots);

  /** What was seen of each picture, by its `pictureKey`: to look at one of several megabytes takes longer than to draw the rest. */
  const seen = useRef(new Map<string, { uri: string; src: string | null; behind: CSSProperties }>());
  const lookAt = (picture: Picture | null | undefined) => {
    const key = picture == null ? null : pictureKey(picture);
    const uri = key === null ? undefined : images[key]?.uri;
    if (key === null || uri === undefined) return undefined;
    const before = seen.current.get(key);
    if (before?.uri === uri) return before;
    const src = safeImageSrc(uri);
    const now = { uri, src, behind: src === null ? {} : { backgroundImage: `url("${src}")` } };
    seen.current.set(key, now);
    return now;
  };
  /** A picture behind all or behind the page, if it is one that may be drawn. */
  const behind = (picture: Picture | null | undefined): CSSProperties => lookAt(picture)?.behind ?? {};

  const grid = useRef<HTMLDivElement>(null);
  const corner = usePointerDrag<{ button: EditButton; size: Size; fits: boolean }>({
    from: () => (onSize === undefined ? null : chosen),
    over: (x, y, id) => {
      const button = template.buttons.find((one) => one.id === id);
      const box = grid.current?.getBoundingClientRect();
      if (button === undefined || box === undefined) return null;
      const upTo = (at: number, length: number, cells: number) => Math.ceil((at / length) * cells - INTO);
      const size = {
        rowSpan: Math.max(1, upTo(y - box.top, box.height, rows) - button.row),
        colSpan: Math.max(1, upTo(x - box.left, box.width, cols) - button.col),
      };
      return { button, size, fits: "template" in resized(template, id, size) };
    },
    drop: (_, { button, size }) => onSize?.(button, size),
  });
  /** Up to where the button would reach, inside the page. */
  const reach = ({ button: { row, col }, size, fits }: NonNullable<typeof corner.at>) => (
    <span
      className="editor-panel__reach"
      data-drop={fits ? "yes" : "no"}
      style={{
        gridArea: `${row + 1} / ${col + 1} / span ${Math.min(size.rowSpan, rows - row)} / span ${Math.min(size.colSpan, cols - col)}`,
      }}
    />
  );

  /** What says of a cell that a button may be dropped on it. */
  const target = (place: EditPlace, row: number, col: number) => {
    const spot = spotKey({ place, row, col });
    return { "data-spot": spot, "data-drop": over?.spot === spot ? (over.fits ? "yes" : "no") : undefined };
  };
  const drawn = (written: EditButton) => {
    const face = written.id === chosen ? chosenFace : null;
    const button = shownFace(written, face);
    const measures = measured(button, widgets);
    const does = [
      measures,
      // One with a widget may do nothing with a tap.
      (measures === null || button.tap !== null) && actionSummary(button.tap, template, say),
      button.longPress && say.longPress(actionSummary(button.longPress, template, say)),
      button.doubleTap && say.doubleTap(actionSummary(button.doubleTap, template, say)),
    ].filter(Boolean);
    const { icon, image, hideLabel } = button.look;
    const glass = glassOf(looks, button);
    const picture = lookAt(glass == null ? (glass === null ? null : image) : { kind: "file", path: glass })?.src ?? null;
    const widget = button.widget == null ? undefined : looks?.widgets?.[button.id];
    const drawing = icon === null ? undefined : images[pictureKey(icon)];
    const isInSidebar = button.place.kind === "sidebar";
    // Beside its icon there is only room for the name in a page of few buttons.
    // A state can have a name that is empty: nothing is read on the button, which is still called as it is.
    const isEmpty = face !== null && written.faces[face]?.label === "";
    const name = calledAs(isEmpty ? written : button, say);
    // A Quit with nothing else to be seen says its name, as on the panel.
    const isHidden = hideLabel && !(isQuit(button.tap) && icon === null && image === null);
    const isNamed = !isHidden && !isEmpty && (drawing === undefined || (!isDense && !isInSidebar));
    return (
      <button
        key={button.id}
        type="button"
        className="editor-panel__button"
        style={{
          gridArea: `${button.row + 1} / ${button.col + 1} / span ${button.rowSpan} / span ${button.colSpan}`,
          ...lookOf(looks, button.id, face)?.vars,
          ...(widget !== undefined && looks?.widgetKeys?.[button.id]?.vars),
        }}
        aria-label={name}
        title={does.join("\n")}
        aria-pressed={button.id === chosen}
        aria-busy={isPending?.(written) || undefined}
        {...target(button.place, button.row, button.col)}
        data-button={button.id}
        data-dragged={button.id === dragged || undefined}
        data-touched={button.id === pressed || undefined}
        onKeyDown={(event) => {
          const [rows, cols] = ARROWS[event.key] ?? [0, 0];
          if (!event.ctrlKey || (rows === 0 && cols === 0)) return;
          if ((event.shiftKey ? onSize : onNudge) === undefined) return;
          event.preventDefault();
          if (event.shiftKey) onSize?.(button, { rowSpan: button.rowSpan + rows, colSpan: button.colSpan + cols });
          else onNudge?.(button, rows, cols);
        }}
        data-more={button.longPress !== null || button.doubleTap !== null || undefined}
        data-absent={whyAbsent(written, launchers, say, saved) !== null || undefined}
        onClick={() => onChoose(button.id)}
      >
        {picture !== null && <img className="editor-panel__image" src={picture} alt="" draggable={false} />}
        {drawing !== undefined && (
          <span className="editor-panel__icon">
            <span className="editor-panel__disc" />
            <ButtonIcon image={drawing} />
          </span>
        )}
        {widget !== undefined && (
          // It is called as the button: the number is always the same one, and only to be seen.
          <WidgetCell widget={widget} look={drawings[widget.look] ?? ""} label={name} hideLabel={hideLabel} hasImage={picture !== null} motion="still" />
        )}
        {isNamed && widget === undefined && <span className="editor-panel__name">{name}</span>}
        {onSize !== undefined && button.id === chosen && button.place.kind === "page" && (
          <span
            data-corner
            className="editor-panel__corner"
            title={say.pullCorner}
            {...corner.props}
            onPointerDown={(event) => {
              corner.props.onPointerDown(event);
              // It is so small that the mouse is out of it before it drags.
              event.currentTarget.setPointerCapture(event.pointerId);
            }}
            // The click that ends a pull is not a press on the button.
            onClick={(event) => event.stopPropagation()}
          />
        )}
      </button>
    );
  };

  const gap = (place: EditPlace, row: number, col: number) => (
    <button
      key={`${row}/${col}`}
      type="button"
      className="editor-panel__gap"
      {...target(place, row, col)}
      style={{ gridArea: `${row + 1} / ${col + 1}` }}
      aria-label={say.addHere}
      title={say.addHere}
      onClick={() => onAdd?.(place, row, col)}
    >
      +
    </button>
  );
  return (
    <div
      className="editor-panel"
      role="group"
      aria-label={say.panel}
      data-dense={isDense || undefined}
      data-panel-background={lookAt(template.panelBackground)?.src != null || undefined}
      data-least={least.width}
      style={{
        ...looks?.panel,
        ...behind(template.panelBackground),
        ...({
          "--editor-shape": real.width / real.height,
          "--editor-real-width": real.width,
          "--editor-label": parseFloat(looks?.panel[LABEL_SIZE] ?? "") || LABEL,
          "--editor-least-width": `${least.width}px`,
          "--editor-least-height": `${least.height}px`,
        } as CSSProperties),
      }}
    >
      <div
        ref={grid}
        className="editor-panel__page"
        style={{
          gridTemplateRows: `repeat(${rows}, minmax(0, 1fr))`,
          gridTemplateColumns: `repeat(${cols}, minmax(0, 1fr))`,
          ...behind(shown?.background ?? template.background),
        }}
      >
        {on(page).map(drawn)}
        {onAdd !== undefined && shown !== undefined && freeCells(template, shown).map(([row, col]) => gap(shown.place, row, col))}
        {corner.at !== null && reach(corner.at)}
      </div>
      <div className="editor-panel__sidebar" style={{ gridTemplateRows: `repeat(${slots}, minmax(0, 1fr))` }}>
        {sidebar.map((button) => drawn({ ...button, col: 0 }))}
        {hasSlot && freeSlot !== undefined && gap({ kind: "sidebar" }, freeSlot, 0)}
      </div>
    </div>
  );
}
