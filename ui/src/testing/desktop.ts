import type { ComponentDto, RenderView } from "../adapters/panelApi";
import desktop from "./fixtures/bundled/desktop.json";
import meters from "./fixtures/bundled/desktop-levels.json";

/** What the clock of the page `home` says in the stories, which have no computer to read. */
const CLOCK = "21:36";

/** The processor and the memory of `home`, calm, as Rust sends them, by their ids. */
const METERS = Object.fromEntries((meters.levels.ok as unknown as ComponentDto[]).map((key) => [key.id, key]));

/** The drawings Plinth brings, the same files the program reads. */
const drawings = import.meta.glob<string>("../../../plugins/*/looks/*.svg", { query: "?raw", import: "default" });

/** What `widget_looks` answers: each drawing by its name, `performance-meter/radar`. */
async function looksOfPlinth(): Promise<Record<string, string>> {
  const all = Object.entries(drawings).map(async ([path, load]) => {
    const [, plugin, look] = /plugins\/([^/]+)\/looks\/(.+)\.svg$/.exec(path)!;
    return [`${plugin}/${look}`, await load()] as const;
  });
  return Object.fromEntries(await Promise.all(all));
}

/**
 * The moving pictures of the built-in `desktop/`, from the template's own folder, by the paths of
 * `files`: they weigh megabytes, so they are only loaded to show it and its fixture does not copy them.
 */
async function movingPictures(): Promise<Record<string, string>> {
  const [cabin, scope, games, windows, media] = await Promise.all([
    import("../../../crates/plinth-tauri/bundled-templates/desktop/images/cabin.webp?inline"),
    import("../../../crates/plinth-tauri/bundled-templates/desktop/images/scope.webp?inline"),
    import("../../../crates/plinth-tauri/bundled-templates/desktop/images/games.webp?inline"),
    import("../../../crates/plinth-tauri/bundled-templates/desktop/images/windows.webp?inline"),
    import("../../../crates/plinth-tauri/bundled-templates/desktop/images/media.webp?inline"),
  ]);
  const pictures: Record<string, string> = {
    "images/cabin.webp": cabin.default,
    "images/scope.webp": scope.default,
    "images/games.webp": games.default,
    "images/windows.webp": windows.default,
    "images/media.webp": media.default,
  };
  return Object.fromEntries(Object.entries<string>(desktop.files).map(([id, path]) => [id, pictures[path]]));
}

/** The built-in `desktop/`, the template Plinth opens with, as Rust draws it in the window, its images and the drawings of its meters. */
export async function desktopPanel(): Promise<{ view: RenderView; images: Record<string, string>; looks: Record<string, string> }> {
  const view = desktop.view as unknown as RenderView;
  const { page } = view.view;
  const components = page.components.map((key) => (key.id === "clock" ? { ...key, label: CLOCK } : (METERS[key.id] ?? key)));
  return {
    view: { ...view, view: { ...view.view, page: { ...page, components } } },
    images: { ...desktop.images, ...meters.images, ...(await movingPictures()) },
    looks: await looksOfPlinth(),
  };
}
