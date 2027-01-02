import type { ComponentDto, RenderView } from "../adapters/panelApi";
import meters from "./fixtures/bundled/contraband-levels.json";
import dev from "./fixtures/reference/contraband-dev.json";
import { looksOfPlinth } from "./looks";

/** What the clock of the page `home` says in the stories, which have no computer to read. */
const CLOCK = "21:36";

/** What the processor and the memory read, calm, by their ids: its two keys are those of `contraband/`, on screens of its own. */
const READ = Object.fromEntries((meters.levels.ok as unknown as ComponentDto[]).map(({ id, widget }) => [id, widget]));

/**
 * The moving pictures of the reference template `contraband-dev/`, from its own folder, by the paths of `files`: they
 * weigh megabytes, so they are only loaded to show it and its fixture does not copy them.
 */
async function movingPictures(): Promise<Record<string, string>> {
  const [roof, agents, tabs, panes] = await Promise.all([
    import("../../../crates/plinth-tauri/tests/reference/contraband-dev/images/roof.webp?inline"),
    import("../../../crates/plinth-tauri/tests/reference/contraband-dev/images/agents.webp?inline"),
    import("../../../crates/plinth-tauri/tests/reference/contraband-dev/images/tabs.webp?inline"),
    import("../../../crates/plinth-tauri/tests/reference/contraband-dev/images/panes.webp?inline"),
  ]);
  const pictures: Record<string, string> = {
    "images/roof.webp": roof.default,
    "images/agents.webp": agents.default,
    "images/tabs.webp": tabs.default,
    "images/panes.webp": panes.default,
  };
  return Object.fromEntries(Object.entries<string>(dev.files).map(([id, path]) => [id, pictures[path]]));
}

/** The reference template `contraband-dev/`, as Rust draws it in the window, its images and the drawings of its meters. */
export async function contrabandDevPanel(): Promise<{ view: RenderView; images: Record<string, string>; looks: Record<string, string> }> {
  const view = dev.view as unknown as RenderView;
  const { page } = view.view;
  const components = page.components.map((key) => {
    if (key.id === "clock") return { ...key, label: CLOCK };
    return READ[key.id] === undefined ? key : { ...key, widget: READ[key.id] };
  });
  return {
    view: { ...view, view: { ...view.view, page: { ...page, components } } },
    images: { ...dev.images, ...(await movingPictures()) },
    looks: await looksOfPlinth(),
  };
}
