import { usePanelStore } from "../store/panelStore";
import { themeStyle } from "../theme";
import { PageView } from "./PageView";
import { Sidebar } from "./Sidebar";

/**
 * The panel layout: the sidebar on its side, and the current page, under the
 * template's theme and effects. `data-press` picks the press feedback of every
 * button, the sidebar's too, in panel.css.
 */
export function Panel() {
  const view = usePanelStore((s) => s.view);
  const lastDirection = usePanelStore((s) => s.lastDirection);
  const page = view?.pages[view.currentPage];
  if (!view || !page) return null;

  const sidebar = <Sidebar components={view.sidebar} locked={view.locked} />;
  return (
    <div
      className="panel"
      data-side={view.sidebarSide}
      data-locked={String(view.locked)}
      data-press={view.effects.press}
      style={themeStyle(view.theme)}
    >
      {view.sidebarSide === "left" && sidebar}
      <PageView
        components={page.components}
        rows={page.rows}
        cols={page.cols}
        grid={view.grid}
        pageIndex={view.currentPage}
        direction={lastDirection}
        locked={view.locked}
        transitionMs={view.pageTransitionMs}
        transition={view.effects.pageTransition}
      />
      {view.sidebarSide === "right" && sidebar}
    </div>
  );
}
