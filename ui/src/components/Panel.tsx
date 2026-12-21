import { type CSSProperties, useEffect } from "react";

import { touchEnded } from "../adapters/panelApi";
import { usePanelStore } from "../store/panelStore";
import { themeStyle } from "../theme";
import { createTouchEnd } from "../touchEnd";
import { PageView } from "./PageView";
import { QuitDialog } from "./QuitDialog";
import { Sidebar } from "./Sidebar";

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
 * The panel layout: the sidebar on its side, and the page of the view on
 * screen, under the template's theme and effects. `data-press` picks the
 * press feedback of every button, the sidebar's too, in panel.css, and
 * `data-long-press` how a long press shows it is coming, over
 * `--rt-long-press-ms`. `data-plinth-theme` names the theme for tests
 * only: no rule of panel.css depends on it. Over it all, while a Quit
 * waits for its answer, the quit dialog.
 */
export function Panel() {
  const view = usePanelStore((s) => s.view);
  const quitPrompt = usePanelStore((s) => s.quitPrompt);
  const confirmQuit = usePanelStore((s) => s.confirmQuit);
  const cancelQuit = usePanelStore((s) => s.cancelQuit);
  useTouchEnd();
  useQuitPromptClosesOnLeave(view?.generation, view?.view.key);
  if (!view) return null;

  const sidebar = (
    <Sidebar
      components={view.sidebar}
      locked={view.locked}
      mouseGuard={view.mouseGuard}
      viewKey={view.view.key}
      location={view.view.location}
      indicator={view.sidebarIndicator}
    />
  );
  return (
    <div
      className="panel"
      data-side={view.sidebarSide}
      data-locked={String(view.locked)}
      data-press={view.effects.press}
      data-long-press={view.effects.longPress}
      data-motion={view.motion}
      data-plinth-theme={view.themeName}
      style={{ ...themeStyle(view.theme), "--rt-long-press-ms": `${view.gestures.longPressMs}ms` } as CSSProperties}
    >
      {view.sidebarSide === "left" && sidebar}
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
        mouseGuard={view.mouseGuard}
      />
      {view.sidebarSide === "right" && sidebar}
      {quitPrompt !== null && <QuitDialog onConfirm={() => void confirmQuit()} onCancel={cancelQuit} />}
    </div>
  );
}
