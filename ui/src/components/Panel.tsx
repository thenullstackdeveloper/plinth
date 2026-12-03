import { usePanelStore } from "../store/panelStore";
import { themeStyle } from "../theme";
import { PageView } from "./PageView";
import { Sidebar } from "./Sidebar";

/**
 * The panel layout: the sidebar on its side, and the page of the view on
 * screen, under the template's theme and effects. `data-press` picks the
 * press feedback of every button, the sidebar's too, in panel.css.
 */
export function Panel() {
  const view = usePanelStore((s) => s.view);
  if (!view) return null;

  const sidebar = <Sidebar components={view.sidebar} locked={view.locked} viewKey={view.view.key} />;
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
        page={view.view.page}
        viewKey={view.view.key}
        generation={view.generation}
        change={view.transition}
        grid={view.grid}
        locked={view.locked}
        transitionMs={view.pageTransitionMs}
        transition={view.effects.pageTransition}
      />
      {view.sidebarSide === "right" && sidebar}
    </div>
  );
}
