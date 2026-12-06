import { useEffect } from "react";

import { touchEnded } from "../adapters/panelApi";
import { usePanelStore } from "../store/panelStore";
import { themeStyle } from "../theme";
import { createTouchEnd } from "../touchEnd";
import { PageView } from "./PageView";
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
 * The panel layout: the sidebar on its side, and the page of the view on
 * screen, under the template's theme and effects. `data-press` picks the
 * press feedback of every button, the sidebar's too, in panel.css.
 */
export function Panel() {
  const view = usePanelStore((s) => s.view);
  useTouchEnd();
  if (!view) return null;

  const sidebar = (
    <Sidebar
      components={view.sidebar}
      locked={view.locked}
      viewKey={view.view.key}
      location={view.view.location}
    />
  );
  return (
    <div
      className="panel"
      data-side={view.sidebarSide}
      data-locked={String(view.locked)}
      data-press={view.effects.press}
      data-motion={view.motion}
      style={themeStyle(view.theme)}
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
      />
      {view.sidebarSide === "right" && sidebar}
    </div>
  );
}
