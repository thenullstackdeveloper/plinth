import type { RenderView } from "../adapters/panelApi";
import desktop from "./fixtures/bundled/desktop.json";

/** What each reading of the page `home` says in the stories, which have no computer to read. */
const READINGS: Record<string, string> = { clock: "21:36", cpu: "CPU 12%", memory: "RAM 41%" };

/** The built-in `desktop/`, the template Plinth opens with, as Rust draws it in the window, and its images. */
export function desktopPanel(): { view: RenderView; images: Record<string, string> } {
  const view = desktop.view as unknown as RenderView;
  const { page } = view.view;
  const components = page.components.map((key) => (key.id in READINGS ? { ...key, label: READINGS[key.id] } : key));
  return { view: { ...view, view: { ...view.view, page: { ...page, components } } }, images: desktop.images };
}
