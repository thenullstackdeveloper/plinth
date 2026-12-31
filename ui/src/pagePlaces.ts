import type { EditAction, EditButton, EditFolder, EditPage, EditPlace, EditTemplate } from "./adapters/panelApi";
import { placeKey } from "./store/editorStore";

/** What is taken away: a page, or a folder by its id. */
export type Target = { page: EditPlace } | { folder: string };

/** A button that led to what goes, as it was, and what of it goes too: all of it, one of its gestures or a step of a macro. */
export type Gone = { button: EditButton; what: "all" | "longPress" | "doubleTap" | "step" };

/**
 * What is left without a page or a folder (`template`), and what goes: the buttons that were on it, the folders
 * that only it led to, and what of the other buttons led there (`links`).
 */
export type Leaving = { template: EditTemplate; buttons: EditButton[]; folders: EditFolder[]; links: Gone[] };

/** Why a page is not taken away: it is the only one of its template or of its folder. */
export type WhyItStays = "onlyPage";

/** The folder of a place, null for the root; undefined for the sidebar, which is in none. */
const folderOf = (place: EditPlace): string | null | undefined => (place.kind === "page" ? place.folder : undefined);

const GO_TO = "app.go_to_page:";
const OPEN = "app.open_folder:";

/** The actions of the panel in `action`: itself, or those of a macro. In a loop there are none. */
const appsOf = (action: EditAction | null): string[] => {
  if (action?.kind === "app") return [action.action];
  if (action?.kind !== "steps") return [];
  return action.steps.flatMap((step) => (step.kind === "app" ? [step.action] : []));
};

/** The folders that `button` opens, by their ids. Its states only press keys. */
const opensOf = ({ tap, longPress, doubleTap }: EditButton): string[] =>
  [tap, longPress, doubleTap]
    .flatMap(appsOf)
    .filter((action) => action.startsWith(OPEN))
    .map((action) => action.slice(OPEN.length));

/** The buttons of `template` as its file has them: page by page, and the sidebar at the end. */
const byPage = ({ pages, buttons }: EditTemplate): EditButton[] => {
  const keys = [...pages.map(({ place }) => placeKey(place)), "sidebar"];
  return keys.flatMap((key) => buttons.filter(({ place }) => placeKey(place) === key));
};

/** The folders there is a way to from the root and the sidebar. */
function reached({ buttons, folders }: EditTemplate): Set<string> {
  const there = new Set<string>();
  const isSeen = ({ place }: EditButton) => {
    const folder = folderOf(place);
    return folder == null || there.has(folder);
  };
  for (let before = -1; before !== there.size; ) {
    before = there.size;
    const open = new Set(buttons.filter(isSeen).flatMap(opensOf));
    for (const { id } of folders) if (open.has(id)) there.add(id);
  }
  return there;
}

/** What is left of `action` once `goes` go; null for nothing. The waits a macro is left with at its end go too. */
function without(action: EditAction, goes: ReadonlySet<string>): EditAction | null {
  if (!appsOf(action).some((one) => goes.has(one))) return action;
  if (action.kind !== "steps") return null;
  const steps = action.steps.filter((step) => step.kind !== "app" || !goes.has(step.action));
  while (steps.at(-1)?.kind === "wait") steps.pop();
  return steps.length === 0 ? null : { ...action, steps };
}

/** `button` without what leads to `goes`, and what of it that is. Without its tap it goes whole: the others cannot be alone. */
function unlinked(button: EditButton, goes: ReadonlySet<string>): { left: EditButton | null; links: Gone[] } {
  const left = { ...button };
  const links: Gone[] = [];
  for (const gesture of ["tap", "longPress", "doubleTap"] as const) {
    const action = button[gesture];
    if (action === null) continue;
    const rest = without(action, goes);
    if (rest === action) continue;
    if (rest === null && gesture === "tap") return { left: null, links: [{ button, what: "all" }] };
    left[gesture] = rest;
    links.push({ button, what: rest === null && gesture !== "tap" ? gesture : "step" });
  }
  return { left: links.length === 0 ? button : left, links };
}

/** The folder whose page has the first button that opens the folder `id`, as Rust reads it; none if the root or the sidebar has one. */
function parentOf(id: string, buttons: EditButton[]): string | null {
  const from = buttons.filter((button) => opensOf(button).includes(id)).map(({ place }) => folderOf(place) ?? null);
  const others = from.filter((folder) => folder !== id);
  return others.includes(null) ? null : (others.at(0) ?? null);
}

/** `template` without a page or the `folders`, with all that is in them and all that leads there. */
function takenAway(template: EditTemplate, page: EditPlace | null, folders: ReadonlySet<string>): Leaving {
  const goesWith = (place: EditPlace) => {
    const folder = folderOf(place);
    return (page !== null && placeKey(place) === placeKey(page)) || (folder != null && folders.has(folder));
  };
  const goes = new Set([...folders].map((id) => OPEN + id));
  // A page of a folder is only gone to from inside, one after another.
  if (page?.kind === "page" && page.folder === null) goes.add(GO_TO + page.page);
  const links: Gone[] = [];
  const buttons = template.buttons.flatMap((button) => {
    if (goesWith(button.place)) return [];
    const { left, links: its } = unlinked(button, goes);
    links.push(...its);
    return left === null ? [] : [left];
  });
  const left = { ...template, pages: template.pages.filter(({ place }) => !goesWith(place)), buttons };
  const inOrder = byPage(left);
  return {
    template: {
      ...left,
      folders: template.folders.filter(({ id }) => !folders.has(id)).map((folder) => ({ ...folder, parent: parentOf(folder.id, inOrder) })),
    },
    buttons: template.buttons.filter(({ place }) => goesWith(place)),
    folders: template.folders.filter(({ id }) => folders.has(id)),
    links,
  };
}

/** `template` without `target` and all that led to it; or why it stays. */
export function leaving(template: EditTemplate, target: Target): Leaving | { why: WhyItStays } {
  const page = "page" in target ? target.page : null;
  if (page !== null && template.pages.filter(({ place }) => folderOf(place) === folderOf(page)).length <= 1) return { why: "onlyPage" };
  const gone = new Set("folder" in target ? [target.folder] : []);
  // One that nothing opened already is not of this.
  const before = reached(template);
  for (;;) {
    const result = takenAway(template, page, gone);
    const after = reached(result.template);
    const cutOff = result.template.folders.filter(({ id }) => before.has(id) && !after.has(id));
    if (cutOff.length === 0) return result;
    // What opened them may have been part of a button that goes: with them gone, more can go.
    for (const { id } of cutOff) gone.add(id);
  }
}

/** A page, and the folders that are opened from it, each with its own pages. */
export type Branch = { page: EditPage; folders: { folder: EditFolder; pages: Branch[] }[] };

/** The pages and the folders of `template`, each once: those the sidebar opens, apart. */
export function inTree(template: EditTemplate): { pages: Branch[]; sidebar: Branch["folders"] } {
  /** The folders not placed yet, by their ids. */
  const left = new Map(template.folders.map((folder) => [folder.id, folder]));
  /** The pages that are in the tree by now, each with its folders. */
  const there = new Map<string, Branch>();
  const enter = (folder: string | null): Branch[] =>
    template.pages
      .filter(({ place }) => folderOf(place) === folder)
      .map((page) => {
        const branch: Branch = { page, folders: [] };
        there.set(placeKey(page.place), branch);
        return branch;
      });
  const put = (id: string, into: Branch["folders"]) => {
    const folder = left.get(id);
    if (folder === undefined) return;
    left.delete(id);
    into.push({ folder, pages: enter(id) });
  };
  const opened = (key: string) => template.buttons.filter(({ place }) => placeKey(place) === key).flatMap(opensOf);

  const pages = enter(null);
  const sidebar: Branch["folders"] = [];
  for (const id of opened("sidebar")) put(id, sidebar);
  for (;;) {
    // Only from where there is a way by now: two folders that open each other would be lost, each under the other.
    const now = template.pages.map(({ place }) => placeKey(place)).filter((key) => there.has(key));
    const before = left.size;
    for (const key of now) for (const id of opened(key)) put(id, there.get(key)?.folders ?? []);
    if (left.size !== before) continue;
    const [first] = left.keys();
    if (first === undefined) return { pages, sidebar };
    // Nothing opens it in the draft, which cannot be saved so: it is seen all the same, apart too.
    put(first, sidebar);
  }
}

/** `page_1` or `folder_1`, or the first one after it that is in none of the templates. */
export function freshPlaceId(kind: "page" | "folder", ...templates: (EditTemplate | null)[]): string {
  const taken = new Set(
    templates.flatMap((template) => {
      if (template === null) return [];
      if (kind === "folder") return template.folders.map(({ id }) => id);
      return template.pages.flatMap(({ place }) => (place.kind === "page" ? [place.page] : []));
    }),
  );
  let n = 1;
  while (taken.has(`${kind}_${n}`)) n += 1;
  return `${kind}_${n}`;
}
