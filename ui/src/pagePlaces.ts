import type { EditAction, EditApart, EditButton, EditFolder, EditPage, EditPlace, EditTemplate } from "./adapters/panelApi";
import { placeKey } from "./store/editorStore";

/** What a button is asked with, by its field. */
export const GESTURES = ["tap", "longPress", "doubleTap"] as const;
export type Gesture = (typeof GESTURES)[number];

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

/** The folders that `actions` open, by their ids. */
const openedBy = (actions: (EditAction | null)[]): string[] =>
  actions
    .flatMap(appsOf)
    .filter((action) => action.startsWith(OPEN))
    .map((action) => action.slice(OPEN.length));

/** The folders that `button` opens as it is shown. Its states only press keys. */
const opensOf = ({ tap, longPress, doubleTap }: EditButton): string[] => openedBy([tap, longPress, doubleTap]);

/** Whether `button` opens the folder `id`, in some language. */
export const opensFolder = (button: EditButton, id: string): boolean => openedInAny(button).includes(id);

/** What `gesture` does in the other languages of `button`. */
const othersOf = ({ apart = [] }: EditButton, gesture: Gesture): EditApart[] => apart.filter((one) => one.gesture === gesture);

/** The folders that `button` opens in some language, first those it opens as it is shown. */
const openedInAny = (button: EditButton): string[] => [...opensOf(button), ...openedBy((button.apart ?? []).map(({ action }) => action))];

/** `button` with those others, or without any. */
function withOthers(button: EditButton, apart: EditApart[]): EditButton {
  const { apart: _, ...bare } = button;
  return apart.length === 0 ? bare : { ...bare, apart };
}

/**
 * Each language some button of `template` does something else in, and null for the one it is shown in. What a button does
 * on its own, beside its others, is what who has English is given, and whoever has no other.
 */
const languagesOf = ({ buttons }: EditTemplate): (string | null)[] => [
  ...new Set([null, ...buttons.flatMap(({ apart = [] }) => apart.map(({ language }) => language ?? "en"))]),
];

/** What `gesture` does for who has `language`: what it does in it, or in English, which can be what the button does on its own. */
function inLanguage(button: EditButton, gesture: Gesture, language: string | null): EditAction | null {
  const others = othersOf(button, gesture);
  if (language === null || others.length === 0) return button[gesture];
  const own = others.find((one) => one.language === language);
  if (own === undefined && button.keysLanguage === language) return button[gesture];
  const its = [
    own,
    others.find((one) => one.language === "en"),
    others.find((one) => one.language?.startsWith("en-")),
    others.find((one) => one.language === null),
  ].find((one) => one !== undefined);
  return its === undefined ? button[gesture] : its.action;
}

/** The buttons of `template` as its file has them: page by page, and the sidebar at the end. */
const byPage = ({ pages, buttons }: EditTemplate): EditButton[] => {
  const keys = [...pages.map(({ place }) => placeKey(place)), "sidebar"];
  return keys.flatMap((key) => buttons.filter(({ place }) => placeKey(place) === key));
};

/** The folders there is a way to from the root, the sidebar and the folders `from`, for who has `language`. */
function reached({ buttons, folders }: EditTemplate, language: string | null, from: Iterable<string> = []): Set<string> {
  const there = new Set<string>(from);
  const isSeen = ({ place }: EditButton) => {
    const folder = folderOf(place);
    return folder == null || there.has(folder);
  };
  for (let before = -1; before !== there.size; ) {
    before = there.size;
    const open = new Set(buttons.filter(isSeen).flatMap((button) => openedBy(GESTURES.map((gesture) => inLanguage(button, gesture, language)))));
    for (const { id } of folders) if (open.has(id)) there.add(id);
  }
  return there;
}

/** The folders of `template` that nothing opens, in some language at least. */
export const unreachable = (template: EditTemplate): EditFolder[] => {
  const all = languagesOf(template).map((language) => reached(template, language));
  return template.folders.filter(({ id }) => all.some((there) => !there.has(id)));
};

/** Whether `action` leaves the folder it is in. */
const isWayBack = (action: string): boolean => action === "app.back" || action === "app.home" || action.startsWith(GO_TO);

/** The pages in folders of `template` with no way back, in some language at least: neither on them nor in the sidebar. */
export function shut(template: EditTemplate): EditPlace[] {
  const languages = languagesOf(template);
  const pages = template.pages.map(({ place }) => place).filter((place) => folderOf(place) != null);
  return pages.filter((page) => {
    const near = template.buttons.filter(({ place }) => place.kind === "sidebar" || placeKey(place) === placeKey(page));
    const isLeft = (language: string | null) =>
      near.some((button) => GESTURES.some((gesture) => appsOf(inLanguage(button, gesture, language)).some(isWayBack)));
    return !languages.every(isLeft);
  });
}

/** The first folder that `button` opens and that nobody could without it, in some language at least. */
export function onlyOpenedBy(template: EditTemplate, button: EditButton): EditFolder | undefined {
  const before = unreachable(template);
  const lost = unreachable({ ...template, buttons: template.buttons.filter((one) => one !== button) });
  const opened = openedInAny(button).flatMap((id) => template.folders.filter((folder) => folder.id === id));
  return opened.find((folder) => lost.includes(folder) && !before.includes(folder));
}

/** What is left of `action` once `goes` go; null for nothing. The waits a macro is left with at its end go too. */
function without(action: EditAction, goes: ReadonlySet<string>): EditAction | null {
  if (!appsOf(action).some((one) => goes.has(one))) return action;
  if (action.kind !== "steps") return null;
  const steps = action.steps.filter((step) => step.kind !== "app" || !goes.has(step.action));
  while (steps.at(-1)?.kind === "wait") steps.pop();
  return steps.length === 0 ? null : { ...action, steps };
}

/**
 * `button` without what leads to `goes`, in every language, and what of it that is. A gesture with nothing left in one of
 * them goes in all. Without its tap it goes whole: the others cannot be alone.
 */
function unlinked(button: EditButton, goes: ReadonlySet<string>): { left: EditButton | null; links: Gone[] } {
  const left = { ...button };
  const apart: EditApart[] = [];
  const links: Gone[] = [];
  for (const gesture of GESTURES) {
    const action = button[gesture];
    if (action === null) continue;
    const others = othersOf(button, gesture);
    const rest = without(action, goes);
    const kept = others.flatMap((one) => {
      const rest = without(one.action, goes);
      return rest === null ? [] : [rest === one.action ? one : { ...one, action: rest }];
    });
    const isWhole = rest !== null && kept.length === others.length;
    if (isWhole) apart.push(...kept);
    if (rest === action && kept.every((one, at) => one === others[at]) && isWhole) continue;
    if (!isWhole && gesture === "tap") return { left: null, links: [{ button, what: "all" }] };
    left[gesture] = isWhole ? rest : null;
    links.push({ button, what: !isWhole && gesture !== "tap" ? gesture : "step" });
  }
  return links.length === 0 ? { left: button, links } : { left: withOthers(left, apart), links };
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
  // In each language: who has one is not opened a folder by what a button does in another.
  const languages = languagesOf(template);
  // One that nothing opened already is not of this, unless what goes is what led to it.
  const open = languages.map((language) => reached(template, language));
  const before = languages.map((language) => reached(template, language, gone));
  const lost = before.map((there) => template.folders.filter(({ id }) => !there.has(id)).map(({ id }) => id));
  for (;;) {
    const result = takenAway(template, page, gone);
    const after = languages.map((language) => reached(result.template, language));
    // One that was lost is not only of this if another lost one opens it too.
    const besides = languages.map((language, at) => reached(result.template, language, lost[at]));
    const isLeft = (id: string, at: number) => (open[at].has(id) ? after[at] : besides[at]).has(id);
    const cutOff = result.template.folders.filter(({ id }) => before.some((there, at) => there.has(id) && !isLeft(id, at)));
    if (cutOff.length === 0) return result;
    // What opened them may have been part of a button that goes: with them gone, more can go.
    for (const { id } of cutOff) gone.add(id);
  }
}

/** The field of its file that `action` goes in: with another one, what a button does in its other languages goes. */
function fieldOf(action: EditAction): string {
  if (action.kind === "other") return "app";
  if (action.kind !== "loop") return action.kind;
  const [step, ...more] = action.steps;
  return action.asKeys && more.length === 0 && step?.kind === "keys" && step.holdMs === null ? "loop of keys" : "loop";
}

/**
 * `button`, which has just been changed, with what it does in its other languages as Rust will leave it: another kind of
 * action takes that away, and going back to the one it had in the file, `was`, brings it back, but for what leads to a page
 * or a folder that is no longer in `template`.
 */
export function withItsLanguages(button: EditButton, was: EditButton | undefined, template: EditTemplate): EditButton {
  if (was === undefined || (was.apart === undefined && button.apart === undefined)) return button;
  const pages = template.pages.flatMap(({ place }) => (place.kind === "page" && place.folder === null ? [GO_TO + place.page] : []));
  const isHere = new Set([...template.folders.map(({ id }) => OPEN + id), ...pages]);
  const isGone = (action: string) => (action.startsWith(OPEN) || action.startsWith(GO_TO)) && !isHere.has(action);
  const apart = GESTURES.flatMap((gesture) => {
    const [before, now] = [was[gesture], button[gesture]];
    if (before === null || now === null || fieldOf(before) !== fieldOf(now)) return [];
    const its = othersOf(button, gesture);
    if (its.length > 0) return its;
    const all = othersOf(was, gesture);
    const gone = new Set(all.flatMap(({ action }) => appsOf(action)).filter(isGone));
    const back = all.flatMap((one) => {
      const action = without(one.action, gone);
      return action === null ? [] : [{ ...one, action }];
    });
    return back.length === all.length ? back : [];
  });
  return withOthers(button, apart);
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
  const opened = (key: string) => {
    const there = template.buttons.filter(({ place }) => placeKey(place) === key);
    // One that is only opened in another language is under its page too.
    return [...there.flatMap(opensOf), ...openedBy(there.flatMap(({ apart = [] }) => apart.map(({ action }) => action)))];
  };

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
