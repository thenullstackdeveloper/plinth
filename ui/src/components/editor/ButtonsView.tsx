import { useReducedMotion } from "motion/react";
import { useEffect, useRef, useState } from "react";

import { type DisplaySettings, displaySettings, onPanelChanged, onSettingsChanged } from "../../adapters/panelApi";
import { freeCells, moved, type Spot } from "../../buttonPlaces";
import { shownFace, statesOf } from "../../buttonStates";
import { useKeyLabels, useSay } from "../../keyNames";
import { copyPainted, paintedEditorImages } from "../../image";
import { drawingOf } from "../../look";
import { isReduced } from "../../motion";
import { usePointerDrag } from "../../pointerDrag";
import { changeButton, isLookPending, isNoGapForWidget, isNoRoom, pageTabs, placeKey, useEditorStore } from "../../store/editorStore";
import { subscription } from "../../subscription";
import { useTexts } from "../../texts";
import { ReasonText } from "../ReasonText";
import { ButtonCard } from "./ButtonCard";
import { ButtonList } from "./ButtonList";
import { useCopies } from "./copies";
import { EditorPanel, spotKey, spotOf } from "./EditorPanel";
import { PageSize } from "./PageSize";
import { PagesPane } from "./PagesPane";
import { SaveBar } from "./SaveBar";
import { Sign } from "./Signs";

/** The letter of a shortcut: the one the key writes, or the one of its place on a keyboard that writes no Latin ones. */
const letterOf = ({ key, code }: KeyboardEvent): string =>
  /^[a-z]$/i.test(key) ? key.toLowerCase() : code.replace(/^Key/, "").toLowerCase();

/** How long a button is held over a tab before its page is shown. */
const TAB_MS = 350;
/** How near an end of the row of tabs it scrolls, how much each time, in pixels, and how often. */
const EDGE = 24;
const SCROLLED = 12;
const SCROLL_MS = 40;

/** How the panel moves while the user has chosen nothing, as `Prefs::default` has it. */
const NOTHING_CHOSEN: Pick<DisplaySettings, "motion" | "movingPictures"> = { motion: "always", movingPictures: "quality" };

/**
 * The section of the settings window that changes what the buttons of the template on the panel do. What
 * is changed is a draft: the panel has it once it is saved. The draft is in its store, so another section
 * and back loses nothing.
 */
export function ButtonsView() {
  const { editor: say } = useTexts();
  const labelled = useSay();
  const state = useEditorStore();
  const { editor, template, open, choose, showPage, pane, showPane, change, add, addWidget, remove, removeFolder, move, nudge, resize, resizeButton, duplicate, error } = state;

  useEffect(() => {
    const again = () => void open();
    again();
    const stops = [subscription(onPanelChanged(again)), subscription(onSettingsChanged(again))];
    return () => stops.forEach((stop) => stop());
  }, [open]);

  /**
   * How the user chose that the panel moves, which is chosen in another section: until it is known, no copy is asked
   * for and nothing that moves is painted. If it cannot be read, it moves as it does before anything is chosen.
   */
  const [moves, setMoves] = useState<(Pick<DisplaySettings, "motion" | "movingPictures"> & Partial<Pick<DisplaySettings, "panelWidth" | "panelHeight">>) | null>(null);
  useEffect(() => {
    /** The last time it was asked: an answer to one before is late. */
    let last = 0;
    const read = () => {
      const turn = ++last;
      displaySettings().then(
        (settings) => turn === last && setMoves(settings),
        () => turn === last && setMoves((before) => before ?? NOTHING_CHOSEN),
      );
    };
    read();
    const stop = subscription(onSettingsChanged(read));
    return () => {
      last = -1;
      stop();
    };
  }, []);
  // The system's `null` before its preference is known: as if not reduced.
  const isSystemReduced = useReducedMotion() ?? false;
  const copy = moves === null ? null : copyPainted(isReduced(moves.motion, isSystemReduced), moves.movingPictures);
  // What was just read goes before what was kept of when it was chosen.
  const drawings = { ...state.pictures, ...editor?.images };
  const copies = useCopies(editor, drawings, copy);

  // Another keyboard may be in use when the window comes back.
  useEffect(() => {
    const { read } = useKeyLabels.getState();
    const again = () => void read();
    again();
    window.addEventListener("focus", again);
    return () => window.removeEventListener("focus", again);
  }, []);

  // Not in a field, whose own changes these keys undo; one that waits for a key keeps it.
  useEffect(() => {
    const press = (event: KeyboardEvent) => {
      const isField = event.target instanceof HTMLElement && event.target.closest("input, textarea, select") !== null;
      if (isField || !event.ctrlKey || event.altKey || event.metaKey) return;
      // Nor behind a dialog, that shows the key as it was when it opened.
      if (document.querySelector("dialog[open]") !== null) return;
      const { undo, redo, asking } = useEditorStore.getState();
      if (asking) return;
      const key = letterOf(event);
      if (key === "z" && !event.shiftKey) undo();
      else if (key === "y" || key === "z") redo();
      else return;
      event.preventDefault();
    };
    document.addEventListener("keydown", press);
    return () => document.removeEventListener("keydown", press);
  }, []);

  // The tab of the page shown is in sight, also when a search brought it.
  const tabs = useRef<HTMLDivElement>(null);
  useEffect(() => {
    tabs.current?.querySelector('[aria-selected="true"]')?.scrollIntoView({ block: "nearest", inline: "nearest" });
  }, [state.page]);

  // What closed the pages went with them: the focus goes to what opens them.
  const pagesButton = useRef<HTMLButtonElement>(null);
  const wasPane = useRef(pane);
  useEffect(() => {
    const isClosed = wasPane.current === "pages" && pane === "button";
    wasPane.current = pane;
    if (isClosed && document.activeElement === document.body) pagesButton.current?.focus();
  }, [pane]);

  const side = useRef<HTMLDivElement>(null);
  // What had the focus may go with a change, as the card of a button that is taken away or undone: then the button
  // chosen has it, in the small panel, and the keyboard goes on from there.
  const before = useRef<string | null>(null);
  useEffect(() => {
    const hadOne = before.current !== null;
    before.current = state.chosen;
    const now = document.activeElement;
    if (!hadOne || (now !== null && now !== document.body && !now.matches(":disabled"))) return;
    side.current?.querySelector<HTMLElement>('.editor-panel [aria-pressed="true"]')?.focus();
  }, [template, state.chosen]);

  /** Takes the folder away that only the button chosen opens. What was pressed goes with it: the focus goes to the button chosen now. */
  const takeFolderAway = async (id: string) => {
    await removeFolder(id);
    requestAnimationFrame(() => {
      if (document.activeElement !== document.body) return;
      (side.current?.querySelector<HTMLElement>('.editor-panel [data-button][aria-pressed="true"]') ?? pagesButton.current)?.focus();
    });
  };

  /** The tab a button is held over, whose page is shown in a moment. */
  const waiting = useRef<{ tab: string; timer: ReturnType<typeof setTimeout> } | null>(null);
  const scrolling = useRef<ReturnType<typeof setInterval> | undefined>(undefined);
  const stopWaiting = () => {
    clearInterval(scrolling.current);
    clearTimeout(waiting.current?.timer);
    waiting.current = null;
  };
  /** What a button held at that point does with the tabs: near an end they go on, and else the page of its tab comes. */
  const holdOverTabs = (x: number, y: number) => {
    clearInterval(scrolling.current);
    const row = tabs.current;
    const under = document.elementFromPoint(x, y);
    if (row?.contains(under)) {
      const { left, right } = row.getBoundingClientRect();
      const by = x < left + EDGE ? -SCROLLED : x > right - EDGE ? SCROLLED : 0;
      const most = row.scrollWidth - row.clientWidth;
      if (by < 0 ? row.scrollLeft > 0 : by > 0 && row.scrollLeft < most - 1) {
        stopWaiting();
        scrolling.current = setInterval(() => {
          const before = row.scrollLeft;
          row.scrollLeft += by;
          if (row.scrollLeft === before) holdOverTabs(x, y);
        }, SCROLL_MS);
        return;
      }
    }
    const tab = under?.closest<HTMLElement>("[data-tab]")?.dataset.tab;
    if (tab === waiting.current?.tab) return;
    stopWaiting();
    if (tab !== undefined) waiting.current = { tab, timer: setTimeout(() => showPage(tab), TAB_MS) };
  };
  const drag = usePointerDrag<{ spot: Spot; fits: boolean }>({
    // The corner of the one chosen changes its size, and does not move it.
    from: (target) =>
      editor?.readOnly === null && target.closest("[data-corner]") === null
        ? (target.closest<HTMLElement>("[data-button]")?.dataset.button ?? null)
        : null,
    over: (x, y, id) => {
      holdOverTabs(x, y);
      const key = document.elementFromPoint(x, y)?.closest<HTMLElement>("[data-spot]")?.dataset.spot;
      if (key === undefined || editor === null || template === null) return null;
      const spot = spotOf(key);
      return { spot, fits: "template" in moved(template, id, spot, editor.maxSidebar) };
    },
    drop: (id, { spot }) => {
      stopWaiting();
      void move(id, spot);
    },
    onLeave: (id) => {
      stopWaiting();
      const place = template?.buttons.find((button) => button.id === id)?.place;
      if (place?.kind === "page") showPage(placeKey(place));
    },
  });

  /** The state that is chosen of a button, by its id: null for the button itself. */
  const [chosenState, setChosenState] = useState<{ id: string; face: number | null } | null>(null);

  /** The button whose colour while it is touched is being chosen, by its id. */
  const [touched, setTouched] = useState<string | null>(null);

  if (editor === null || template === null) {
    return error === null ? null : (
      <p className="editor__empty" role="alert">
        <ReasonText reason={error} />
      </p>
    );
  }
  const images = paintedEditorImages(drawings, copies, moves === null || copy === "still");
  const chosen = template.buttons.find(({ id }) => id === state.chosen);
  // Another button begins with its first one, and a file read again may have fewer.
  const states = chosen === undefined ? [] : statesOf(chosen, labelled);
  const isThere = chosenState?.id === chosen?.id && states.some(({ face }) => face === chosenState?.face);
  const face = (isThere ? chosenState?.face : states[0]?.face) ?? null;
  /** Chooses a button; one with something wrong, in the state it is in. */
  const chooseButton = (id: string) => {
    if (state.problem?.button === id) setChosenState({ id, face: state.problem.face });
    else if (id !== state.chosen) setChosenState(null);
    choose(id);
  };
  const readOnly = editor.readOnly !== null;
  const page = template.pages.find(({ place }) => placeKey(place) === state.page);
  const free = page && freeCells(template, page).at(0);
  return (
    <div className="editor">
      <div className="editor__columns">
        <div ref={side} className="editor__side" {...drag.props}>
          <div className="editor__top">
            <div ref={tabs} className="editor__tabs" role="tablist" aria-label={say.pages}>
              {pageTabs(template, say.folderWithoutName).map(({ key, name }) => (
                <button
                  key={key}
                  type="button"
                  role="tab"
                  className="editor__tab"
                  data-tab={key}
                  aria-selected={key === state.page}
                  onClick={() => {
                    showPage(key);
                    // Why another page did not go is not said of this one.
                    if (pane === "pages") showPane(pane);
                  }}
                >
                  {name}
                </button>
              ))}
            </div>
            <button
              ref={pagesButton}
              type="button"
              className="settings-window__button editor__pages"
              aria-pressed={pane === "pages"}
              onClick={() => showPane(pane === "pages" ? "button" : "pages")}
            >
              <Sign name="pages" />
              {say.pages}
            </button>
          </div>
          <EditorPanel
            template={template}
            images={images}
            looks={state.looks}
            isPending={(button) => isLookPending(state, button)}
            pressed={touched}
            launchers={editor.launchers}
            saved={editor.template}
            page={state.page}
            real={moves?.panelWidth && moves.panelHeight ? { width: moves.panelWidth, height: moves.panelHeight } : undefined}
            chosen={state.chosen}
            face={face}
            onChoose={chooseButton}
            maxSidebar={editor.maxSidebar}
            dragged={drag.dragged}
            widgets={editor.widgets}
            over={drag.at && { spot: spotKey(drag.at.spot), fits: drag.at.fits }}
            onNudge={readOnly ? undefined : (button, rows, cols) => void nudge(button.id, { rows, cols })}
            onSize={readOnly ? undefined : (button, size) => resizeButton(button.id, size)}
            onAdd={readOnly ? undefined : add}
          />
          {page !== undefined && (
            <div className="editor__under">
              <PageSize
                template={template}
                page={page}
                limits={editor}
                disabled={readOnly}
                onResize={(rows, cols) => resize(page.place, rows, cols)}
              />
              <span className="editor__under-adds">
                <button
                  type="button"
                  className="settings-window__button"
                  disabled={readOnly || free === undefined}
                  onClick={() => free !== undefined && add(page.place, ...free)}
                >
                  {say.addButton}
                </button>
                {editor.widgets.length > 0 && (
                  // Without a gap it says so, and it keeps the focus.
                  <button type="button" className="settings-window__button editor__add-widget" disabled={readOnly} onClick={addWidget}>
                    {say.addWidget}
                  </button>
                )}
              </span>
              {isNoGapForWidget(state.refused) && (
                <p className="editor__problem" role="alert">
                  {say.noGapForWidget}
                </p>
              )}
            </div>
          )}
          <ButtonList
            template={template}
            images={images}
            launchers={editor.launchers}
            saved={editor.template}
            page={state.page}
            chosen={state.chosen}
            faulty={state.problem?.button ?? null}
            widgets={editor.widgets}
            onChoose={chooseButton}
          />
        </div>
        <div className="editor__main">
          {/* What was being chosen in another template is not for this one, whose buttons and pages can be called the same. */}
          {pane === "pages" && <PagesPane key={state.opened} images={images} />}
          {pane === "button" && chosen === undefined && <p className="editor__hint">{say.chooseAButton}</p>}
          {pane === "button" && chosen !== undefined && (
            <ButtonCard
              key={`${state.opened}/${chosen.id}`}
              template={template}
              button={chosen}
              face={face}
              onFace={(face) => setChosenState({ id: chosen.id, face })}
              lastEmptyName={(face) => state.lastEmptyName(chosen, face)}
              image={drawingOf(images, shownFace(chosen, face).look)}
              images={images}
              launchers={editor.launchers}
              saved={editor.template}
              before={state.inText(chosen)}
              readOnly={readOnly}
              problem={state.problem?.button === chosen.id ? state.problem : null}
              copied={state.copied}
              copiedPlaces={state.copiedFrom?.keys.includes(editor.key) === false ? state.copiedFrom.places : null}
              onCopy={state.copy}
              // That a folder was not added is said in the pages, and that a widget was not, beside what adds it.
              refused={isNoRoom(state.refused) || isNoGapForWidget(state.refused) ? null : state.refused}
              widgets={editor.widgets}
              onPicture={state.keepPicture}
              looks={state.looks}
              looksFailed={state.looksFailed}
              onTouched={(isTouched) => setTouched(isTouched ? chosen.id : null)}
              onRemove={() => void remove(chosen.id)}
              onRemoveFolder={(id) => void takeFolderAway(id)}
              onDuplicate={() => duplicate(chosen.id)}
              onSize={(size) => resizeButton(chosen.id, size)}
              onTemplate={(fn, join) => change(fn, { join })}
              onChange={(button, join) =>
                change((before) => changeButton(before, button.id, () => button), { join })
              }
            />
          )}
        </div>
      </div>
      <SaveBar />
    </div>
  );
}
