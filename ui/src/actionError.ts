import type { ComponentDto, RenderView } from "./adapters/panelApi";

/**
 * What the error strip says, a line each: what did not work, as the user knows it, and what
 * Plinth was trying and why it could not, as Rust wrote it.
 */
export type ActionError = { title: string; reason: string };

/** The label the sidebar draws on `component`: on the lock, what a press on it does now. */
export function sidebarLabel(component: ComponentDto, locked: boolean): string {
  if (component.appAction === "toggle_lock") return locked ? "Unlock" : "Lock";
  return component.label ?? component.id;
}

/** The name of the button `id` of `view`: its label, also when the button hides it, or its id without one. */
function buttonName(view: RenderView | null, id: string): string {
  const inSidebar = view?.sidebar.find((c) => c.id === id);
  const onPage = view?.view.page.components.find((c) => c.id === id);
  const label = view && inSidebar ? sidebarLabel(inSidebar, view.locked) : onPage?.label;
  return label?.trim() ? label : id;
}

/** The first line for a press on the button `id`, as `view` shows it. */
export function pressTitle(view: RenderView | null, id: string): string {
  return `"${buttonName(view, id)}" did not work`;
}

/** The first line for a change of page that failed. */
export const NAVIGATION_TITLE = "The page did not change";

/** The first line for a view that did not come. */
export const LOAD_TITLE = "The panel did not load";
