import type { ComponentDto, RenderView } from "../adapters/panelApi";
import contraband from "./fixtures/bundled/contraband.json";
import meters from "./fixtures/bundled/contraband-levels.json";
import { looksOfPlinth } from "./looks";

/** What the clock of the page `home` says in the stories, which have no computer to read. */
const CLOCK = "21:36";

/** The processor and the memory of `home`, calm, as Rust sends them, by their ids. */
const METERS = Object.fromEntries((meters.levels.ok as unknown as ComponentDto[]).map((key) => [key.id, key]));

/**
 * The moving pictures of the built-in `contraband/`, from the template's own folder, by the paths of
 * `files`: they weigh megabytes, so they are only loaded to show it and its fixture does not copy them.
 */
async function movingPictures(): Promise<Record<string, string>> {
  const [city, planet, apps, appsTall, stereo, stereoTall] = await Promise.all([
    import("../../../crates/plinth-tauri/bundled-templates/contraband/images/city.webp?inline"),
    import("../../../crates/plinth-tauri/bundled-templates/contraband/images/planet.webp?inline"),
    import("../../../crates/plinth-tauri/bundled-templates/contraband/images/case.webp?inline"),
    import("../../../crates/plinth-tauri/bundled-templates/contraband/images/case-tall.webp?inline"),
    import("../../../crates/plinth-tauri/bundled-templates/contraband/images/stereo.webp?inline"),
    import("../../../crates/plinth-tauri/bundled-templates/contraband/images/stereo-tall.webp?inline"),
  ]);
  const pictures: Record<string, string> = {
    "images/city.webp": city.default,
    "images/planet.webp": planet.default,
    "images/case.webp": apps.default,
    "images/case-tall.webp": appsTall.default,
    "images/stereo.webp": stereo.default,
    "images/stereo-tall.webp": stereoTall.default,
  };
  return Object.fromEntries(Object.entries<string>(contraband.files).map(([id, path]) => [id, pictures[path]]));
}

/** The built-in `contraband/`, as Rust draws it in the window, its images and the drawings of its meters. */
export async function contrabandPanel(): Promise<{ view: RenderView; images: Record<string, string>; looks: Record<string, string> }> {
  const view = contraband.view as unknown as RenderView;
  const { page } = view.view;
  const components = page.components.map((key) => (key.id === "clock" ? { ...key, label: CLOCK } : (METERS[key.id] ?? key)));
  return {
    view: { ...view, view: { ...view.view, page: { ...page, components } } },
    images: { ...contraband.images, ...(await movingPictures()) },
    looks: await looksOfPlinth(),
  };
}
