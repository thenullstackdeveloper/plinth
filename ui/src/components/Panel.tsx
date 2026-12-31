import { type CSSProperties, type ReactNode, useEffect } from "react";

import { type RenderView, touchEnded } from "../adapters/panelApi";
import { usePanelStore } from "../store/panelStore";
import { themeStyle } from "../theme";
import { createTouchEnd } from "../touchEnd";
import { ErrorStrip } from "./ErrorStrip";
import { backgroundOf, PageView, useKeyImages } from "./PageView";
import { QuitDialog } from "./QuitDialog";
import { Sidebar } from "./Sidebar";
import { SwitchDialog } from "./SwitchDialog";

/**
 * Asks Rust to put the mouse pointer back a moment after the last finger
 * leaves the panel: a touch on the screen moves it, and a swipe or a touch
 * between the keys sends no press that would put it back. Listens on the
 * window in the capture phase, so no handler can hide a finger from it.
 */
function useTouchEnd() {
  useEffect(() => {
    const fingers = createTouchEnd(touchEnded);
    const down = (e: PointerEvent) => {
      if (e.pointerType === "touch") fingers.down(e.pointerId);
    };
    const up = (e: PointerEvent) => {
      if (e.pointerType === "touch") fingers.up(e.pointerId);
    };
    window.addEventListener("pointerdown", down, true);
    window.addEventListener("pointerup", up, true);
    window.addEventListener("pointercancel", up, true);
    return () => {
      window.removeEventListener("pointerdown", down, true);
      window.removeEventListener("pointerup", up, true);
      window.removeEventListener("pointercancel", up, true);
    };
  }, []);
}

/**
 * Closes the quit dialog, sending nothing, when another template or another
 * page comes on screen. A view answered again for the same template and
 * page, as after a change of settings, leaves it open.
 */
function useQuitPromptClosesOnLeave(generation: number | undefined, viewKey: string | undefined) {
  const cancelQuit = usePanelStore((s) => s.cancelQuit);
  useEffect(() => {
    cancelQuit();
  }, [generation, viewKey, cancelQuit]);
}

/**
 * The panel layout: the sidebar on its side, or in a row over or under the page
 * on a device held upright, and the page of `view`, under
 * the template's theme and effects. `data-press` picks the press feedback of
 * every button, the sidebar's too, in panel.css, and `data-long-press` how a
 * long press shows it is coming, over `--rt-long-press-ms`.
 * `data-plinth-theme` names the theme for tests only: no rule of panel.css
 * depends on it. The template's panel background, when its image is in the
 * store and passes `safeImageSrc`, is painted on the panel itself, outside the
 * page that slides, with `data-panel-background` so the sidebar lets it show
 * through; without one, neither, and the sidebar keeps its colour. `overPage`
 * goes over the page, never the sidebar, and `overAll` over both. It only
 * draws: the settings window shows it small, where nothing can be pressed.
 */
export function PanelScreen({ view, overPage, overAll }: { view: RenderView; overPage?: ReactNode; overAll?: ReactNode }) {
  const images = useKeyImages();

  const backgroundId = view.panelBackgroundId;
  const background = backgroundOf(
    backgroundId !== undefined && Object.hasOwn(images, backgroundId) ? images[backgroundId] : null,
  );
  const hasBackground = background.backgroundImage !== undefined;

  const sidebar = (
    <Sidebar
      components={view.sidebar}
      locked={view.locked}
      mouseGuard={view.mouseGuard}
      language={view.language}
      viewKey={view.view.key}
      location={view.view.location}
      indicator={view.sidebarIndicator}
    />
  );
  const isFirst = view.sidebarSide === "left" || view.sidebarSide === "top";
  return (
    <div
      className="panel"
      data-side={view.sidebarSide}
      data-locked={String(view.locked)}
      data-press={view.effects.press}
      data-long-press={view.effects.longPress}
      data-motion={view.motion}
      data-plinth-theme={view.themeName}
      data-panel-background={hasBackground ? "" : undefined}
      style={
        {
          ...themeStyle(view.theme),
          ...background,
          "--rt-long-press-ms": `${view.gestures.longPressMs}ms`,
        } as CSSProperties
      }
    >
      {isFirst && sidebar}
      <PageView
        page={view.view.page}
        viewKey={view.view.key}
        generation={view.generation}
        change={view.transition}
        grid={view.grid}
        canSwipe={view.canSwipe}
        transitionMs={view.pageTransitionMs}
        transition={view.effects.pageTransition}
        motion={view.motion}
        locked={view.locked}
        mouseGuard={view.mouseGuard}
        language={view.language}
      >
        {overPage}
      </PageView>
      {!isFirst && sidebar}
      {overAll}
    </div>
  );
}

/**
 * The panel of its window: the view on screen, with the error strip over the
 * page while there is an error and, over it all, what the panel asks: whether
 * to change its template, or to quit.
 */
export function Panel() {
  const view = usePanelStore((s) => s.view);
  const error = usePanelStore((s) => s.error);
  const dismissError = usePanelStore((s) => s.dismissError);
  const quitPrompt = usePanelStore((s) => s.quitPrompt);
  const confirmQuit = usePanelStore((s) => s.confirmQuit);
  const cancelQuit = usePanelStore((s) => s.cancelQuit);
  const question = usePanelStore((s) => s.question);
  const answerQuestion = usePanelStore((s) => s.answerQuestion);
  useTouchEnd();
  useQuitPromptClosesOnLeave(view?.generation, view?.view.key);
  if (!view) return null;
  return (
    <PanelScreen
      view={view}
      overPage={error !== null && <ErrorStrip error={error} onDismiss={dismissError} />}
      overAll={
        <>
          {question !== null && (
            <SwitchDialog key={question.id} question={question} onAnswer={(change) => void answerQuestion(change)} />
          )}
          {quitPrompt !== null && <QuitDialog onConfirm={() => void confirmQuit()} onCancel={cancelQuit} />}
        </>
      }
    />
  );
}
