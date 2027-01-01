import type { RenderView } from "./adapters/panelApi";

/**
 * What did not work: a press on a button, by the name it had then; a change of page; the view, which did not come; or a plugin,
 * by its name, which Plinth turned off.
 */
export type Failed = { what: "press"; button: string } | { what: "page" } | { what: "load" } | { what: "plugin"; name: string };

/** What the error strip says: what did not work, and what Plinth was trying and why it could not, as Rust wrote it. */
export type ActionError = { failed: Failed; reason: string };

/** The name of the button `id` of `view`: its label, also when the button hides it, or its id without one. */
export function buttonName(view: RenderView | null, id: string): string {
  const component = view?.sidebar.find((c) => c.id === id) ?? view?.view.page.components.find((c) => c.id === id);
  return component?.label?.trim() ? component.label : id;
}
