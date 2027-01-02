import { create } from "zustand";

import * as panelApi from "../adapters/panelApi";
import {
  type AfterPress,
  type EditAction,
  type EditButton,
  type EditFolder,
  type EditPage,
  type EditPlace,
  type Editor,
  type EditorImage,
  type EditProblem,
  type EditStep,
  type EditTemplate,
  type LooksDto,
  type NotSaved,
  type Picture,
  type Reason,
  reasonOf,
  type Saved,
  type TemplateChoice,
} from "../adapters/panelApi";
import { duplicated, freeCells, moved, nudged, type NotDone, resized, type Size, type Spot } from "../buttonPlaces";
import { isPanelToggle } from "../buttonStates";
import { NO_LOOK, settled } from "../look";
import { freshPlaceId, GESTURES, leaving, onlyOpenedBy, opensFolder, shut, type Target, unreachable, withItsLanguages } from "../pagePlaces";
import { cardOf, inOneOrder, looksInOneOrder, lookOfWidget, newWidget, partsOf } from "../widgets";

/** A place as a text, to compare it. */
export function placeKey(place: EditPlace): string {
  return place.kind === "sidebar" ? "sidebar" : `${place.folder ?? ""}/${place.page}`;
}

/** Whether a place is a page of `folder`, null for the root. */
const inDeck = (place: EditPlace, folder: string | null): boolean => place.kind === "page" && place.folder === folder;

/** Whether a folder has its id from this window: nobody else has seen it. */
export const isIdOfOurs = (folder: string): boolean => /^folder_\d+$/.test(folder);

/** The most letters the name of a page or a folder has, whatever each of them takes, as Rust counts them. */
export const MOST_LETTERS = 24;

/** What a folder without a name is called to ask what is wrong with a draft. */
const standInFor = (folder: EditFolder): string => folder.id.slice(0, MOST_LETTERS);

/** The name of a folder after those it is inside: `Raid › Bosses`. One without a name is called `unnamed`, and never by its id. */
export function folderPath(template: EditTemplate, id: string, unnamed = "…"): string {
  const path: EditFolder[] = [];
  let next: string | null = id;
  while (next !== null) {
    const folder = template.folders.find((one) => one.id === next);
    // Two folders can open each other.
    if (folder === undefined || path.includes(folder)) break;
    path.unshift(folder);
    next = folder.parent;
  }
  if (path.length === 0) return isIdOfOurs(id) ? unnamed : id;
  return path.map(({ name }) => name ?? unnamed).join(" › ");
}

/** The name of a page among those of its folder, or its number without one. */
export function pageName(template: EditTemplate, folder: string | null, page: string): string {
  const deck = template.pages.filter(({ place }) => place.kind === "page" && place.folder === folder);
  const at = deck.findIndex(({ place }) => place.kind === "page" && place.page === page);
  return at === -1 ? page : (deck[at].name ?? String(at + 1));
}

/** What the page or the folder that `action` goes to is called in `template`, or null without a name; undefined if it has none. */
export function placeCalled(action: string, template: EditTemplate): string | null | undefined {
  const [name, id = ""] = action.split(":");
  if (name === "app.open_folder") return template.folders.find((folder) => folder.id === id)?.name;
  if (name !== "app.go_to_page") return undefined;
  return template.pages.find(({ place }) => place.kind === "page" && place.folder === null && place.page === id)?.name;
}

/** Every page as its tab names it, those of a folder with their path, where one without a name is `unnamed`. */
export function pageTabs(template: EditTemplate, unnamed?: string): { key: string; name: string }[] {
  return template.pages.flatMap(({ place }) => {
    if (place.kind !== "page") return [];
    const name = pageName(template, place.folder, place.page);
    return [
      {
        key: placeKey(place),
        name: place.folder === null ? name : `${folderPath(template, place.folder, unnamed)} › ${name}`,
      },
    ];
  });
}

/** A reason of Rust, with what it says it is of. */
export type Told = Reason & Partial<Pick<EditProblem, "reason" | "place" | "folder">>;

/** What a page is left without, or a folder. Rust says which one between accents, and nothing else. */
const WAYS = ["no-way-in", "no-way-out"];

/**
 * `reason` with the page it is of by the name its tab has, which is all that people know of it: Rust says a page
 * without a name by its id. Of a page without buttons it says nothing else between accents. A folder without a name
 * is said as `unnamed`.
 */
export function asSeen(template: EditTemplate, reason: Told, unnamed?: string): Reason {
  const { place, folder } = reason;
  const called = (name: string) => ({ ...reason, message: reason.message.replace(/`.*`/, () => `\`${name}\``) });
  if (reason.reason !== undefined && WAYS.includes(reason.reason)) {
    const said = /`(.*)`/.exec(reason.message)?.[1];
    const isOne = template.folders.some(({ name }) => name === said);
    const one = template.folders.find((one) => {
      if (folder != null) return one.id === folder;
      return !isOne && one.name === null && (one.id === said || standInFor(one) === said);
    });
    return one === undefined ? reason : called(one.name ?? unnamed ?? "…");
  }
  if (folder != null && reason.reason === "template") {
    return { ...reason, message: `\`${folderPath(template, folder, unnamed)}\`: ${reason.message}` };
  }
  const tab = place == null ? undefined : pageTabs(template, unnamed).find(({ key }) => key === placeKey(place));
  if (tab === undefined) return reason;
  if (reason.reason === "empty-page") return called(tab.name);
  return { ...reason, message: `\`${tab.name}\`: ${reason.message}` };
}

/** The buttons in the order they are read: page by page, row by row, and the sidebar at the end. */
export function inOrder(template: EditTemplate): EditButton[] {
  const pages = [...template.pages.map(({ place }) => placeKey(place)), "sidebar"];
  const place = (button: EditButton) => pages.indexOf(placeKey(button.place));
  return [...template.buttons].sort((a, b) => place(a) - place(b) || a.row - b.row || a.col - b.col);
}

/**
 * `button_1`, or the first one after it that is in none of the templates. One taken away keeps its name while
 * its file, or what can be undone, still has it: with its name, a new button would be that one changed.
 */
export function freshId(...templates: (EditTemplate | null)[]): string {
  const taken = new Set(templates.flatMap((template) => template?.buttons.map(({ id }) => id) ?? []));
  let n = 1;
  while (taken.has(`button_${n}`)) n += 1;
  return `button_${n}`;
}

/** What a page or a folder is left without, as Rust says it: a change that does it is not made. */
const CUT_OFF = [...WAYS, "empty-page"];

const A_KEY: EditAction = { kind: "keys", keys: ["a"] };
const A_STEP: EditStep = { kind: "keys", keys: ["a"], holdMs: null };

/**
 * Only where `action` goes, if it is a macro: how long it takes, or ending in a wait, is not looked at. With other
 * languages (`isApart`) it goes on being one, or what it does in them would go.
 */
function whereItGoes<A extends EditAction | null>(action: A, isApart: boolean): A | EditAction {
  if (action?.kind !== "steps" && action?.kind !== "loop") return action;
  const steps = action.steps.filter(({ kind }) => kind === "app");
  if (steps.length > 0) return { kind: "steps", steps };
  if (!isApart) return A_KEY;
  return action.kind === "loop" ? { ...action, steps: [A_STEP], everyMs: 1000 } : { ...action, steps: [A_STEP] };
}

/** What opens the folder `id`. */
const toFolder = (id: string): EditAction => ({ kind: "app", action: `app.open_folder:${id}` });

const BACK: EditAction = { kind: "app", action: "app.back" };

/** Where a background goes: behind the whole panel, behind every page without one of its own, or behind one page. */
export type BackgroundOf = "panel" | "pages" | EditPlace;

/** A button there, without a name or an action. */
function newButton(id: string, place: EditPlace, row: number, col: number): EditButton {
  return {
    id,
    place,
    row,
    col,
    rowSpan: 1,
    colSpan: 1,
    label: "",
    labelLanguage: null,
    tap: null,
    longPress: null,
    doubleTap: null,
    faces: [],
    shows: false,
    look: NO_LOOK,
    copyOf: null,
    keysLanguage: null,
    changesEveryLanguage: false,
    onPanel: { kind: "shown" },
  };
}

/** The pages of `template` without buttons, by their `placeKey`. */
const emptyPages = ({ pages, buttons }: EditTemplate): string[] => {
  const used = new Set(buttons.map(({ place }) => placeKey(place)));
  return pages.map(({ place }) => placeKey(place)).filter((key) => !used.has(key));
};

/**
 * `template` with what its new buttons and folders lack, with something in the pages that were `empty` already and
 * without what may be wrong with the macros that are not as in `saved`, so that a folder cut off is not hidden behind them.
 */
function finished(template: EditTemplate, saved: EditTemplate | null, empty: string[]): EditTemplate {
  const old = new Map(saved?.buttons.map((button) => [button.id, JSON.stringify(button)]));
  const buttons = template.buttons.map((button) => {
    if (old.get(button.id) === JSON.stringify(button)) return button;
    const { apart = [] } = button;
    const does = { ...button };
    for (const gesture of GESTURES) does[gesture] = whereItGoes(button[gesture], apart.some((one) => one.gesture === gesture));
    return {
      ...does,
      label: button.label.trim() === "" ? button.id : button.label,
      tap: does.tap ?? (button.shows ? null : A_KEY),
      // A state leads nowhere, in any language.
      faces: button.faces.map((face) => ({ ...face, tap: whereItGoes(face.tap, false) })),
      ...(apart.length > 0 && { apart: apart.map((one) => ({ ...one, action: whereItGoes(one.action, true) })) }),
    };
  });
  const still = emptyPages(template);
  for (const { place } of template.pages) {
    const key = placeKey(place);
    if (!empty.includes(key) || !still.includes(key)) continue;
    const id = freshId({ ...template, buttons }, saved);
    buttons.push({ ...newButton(id, place, 0, 0), label: id, tap: A_KEY });
  }
  const folders = template.folders.map((folder) => ({ ...folder, name: folder.name ?? standInFor(folder) }));
  return { ...template, folders, buttons };
}

/** `template` with a button at `place` that does `tap`: only to ask Rust. In a full page, in a row more: whether it fits is not what is asked. */
function withWay(template: EditTemplate, place: EditPlace, tap: EditAction, ...known: (EditTemplate | null)[]): EditTemplate {
  const key = placeKey(place);
  const page = template.pages.find((one) => placeKey(one.place) === key);
  if (page === undefined) return template;
  const [row, col] = freeCells(template, page).at(0) ?? [page.rows, 0];
  const id = freshId(template, ...known);
  const pages = template.pages.map((one) => (one === page ? { ...one, rows: Math.max(one.rows, row + 1) } : one));
  return { ...template, pages, buttons: [...template.buttons, { ...newButton(id, place, row, col), label: id, tap }] };
}

const rootOf = (template: EditTemplate, isOne: (key: string) => boolean = () => true): EditPlace | undefined =>
  template.pages.find(({ place }) => inDeck(place, null) && isOne(placeKey(place)))?.place;

/** The folders of `template` that nothing opens: not those that are only lost with another one, which come back with it. */
function lostOf(template: EditTemplate): string[] {
  const lost: string[] = [];
  for (let now = template; ; ) {
    const cut = unreachable(now);
    const root = rootOf(now);
    if (cut.length === 0 || root === undefined) return lost;
    const isInLost = ({ place }: EditButton, id: string) => cut.some((one) => one.id !== id && inDeck(place, one.id));
    // Of some that only open each other, the first.
    const first = cut.find(({ id }) => !now.buttons.some((button) => isInLost(button, id) && opensFolder(button, id))) ?? cut[0];
    lost.push(first.id);
    now = withWay(now, root, toFolder(first.id));
  }
}

/**
 * `template` with a way into each folder, and out of each page of one, that `before` was without: Rust says only the first
 * thing that is wrong, and what was cut off already would hide what a change cuts off. A page that the change leaves without
 * buttons is given none, or that would be hidden. It is only to ask Rust.
 */
function mended(template: EditTemplate, before: EditTemplate, saved: EditTemplate | null): EditTemplate {
  const [had, has] = [before, template].map(({ buttons }) => new Set(buttons.map(({ place }) => placeKey(place))));
  const isLeft = (key: string) => has.has(key) || !had.has(key);
  const closed = shut(before).map(placeKey);
  const root = rootOf(template, isLeft);
  const lost = root === undefined ? [] : lostOf(before).filter((id) => template.folders.some((folder) => folder.id === id));
  const ways = [
    ...lost.map((id) => ({ place: root as EditPlace, tap: toFolder(id) })),
    ...template.pages.flatMap(({ place }) => (closed.includes(placeKey(place)) && isLeft(placeKey(place)) ? [{ place, tap: BACK }] : [])),
  ];
  return ways.reduce((now, { place, tap }) => withWay(now, place, tap, before, saved), template);
}

/** Whether `problem` can still be of `template`: what it lacked is not said once it has it, while it is checked again. */
function isStill(problem: EditProblem, template: EditTemplate): boolean {
  const button = template.buttons.find(({ id }) => id === problem.button);
  if (problem.button !== null && button === undefined) return false;
  switch (problem.reason) {
    case "no-name":
      return button?.label.trim() === "";
    case "no-action":
      return button?.tap === null && !button.shows;
    case "empty-page":
      return problem.place === null || emptyPages(template).includes(placeKey(problem.place));
    case "no-folder-name":
      return template.folders.some(({ id, name }) => id === problem.folder && name === null);
    case "no-way-in":
      return unreachable(template).length > 0;
    default:
      return true;
  }
}

const same = <T>(a: T, b: T) => a === b || JSON.stringify(a) === JSON.stringify(b);

/** The theme `template` is on, whether it writes it or not. */
export const themeOf = ({ theme }: Pick<EditTemplate, "theme">): string => theme.base ?? "default";

/**
 * Whether two templates are the same. What a button is a copy of is no change: once saved, it is one like the others.
 * Nor is the language of a name that a state does not have any more, nor to write the theme there is without any.
 */
function sameTemplate(a: EditTemplate, b: EditTemplate): boolean {
  const bare = (template: EditTemplate) => ({
    ...template,
    // What it changes of its widgets is put last, and nothing is the same as not to say it.
    widgetLooks: undefined,
    looks: looksInOneOrder(template.widgetLooks),
    theme: { ...template.theme, base: themeOf(template) },
    // What a button does in its other languages is put last, wherever it was among its fields.
    buttons: template.buttons.map(({ apart = [], reads = null, widget = null, ...button }) => ({
      ...button,
      copyOf: null,
      faces: button.faces.map((face) => (face.label === null ? { ...face, labelLanguage: null } : face)),
      apart,
      reads,
      widget: widget && inOneOrder(widget),
    })),
  });
  return a === b || same(bare(a), bare(b));
}

/** Whether what is in both is called the same: opened again in another language, it is not. */
function saysTheSame(a: EditTemplate, b: EditTemplate): boolean {
  const labels = ({ label, faces }: EditButton) => JSON.stringify([label, faces.map((face) => face.label)]);
  const said = new Map(a.buttons.map((button) => [button.id, labels(button)]));
  return (
    b.buttons.every((button) => (said.get(button.id) ?? labels(button)) === labels(button)) &&
    same(a.pages.map(({ name }) => name), b.pages.map(({ name }) => name)) &&
    same(a.folders.map(({ name }) => name), b.folders.map(({ name }) => name))
  );
}

/** `editor` with the images of `before` too: a button that goes takes its icon with it, and it can come back. */
function withImagesOf(before: Editor["images"], editor: Editor): Editor {
  return { ...editor, images: { ...before, ...editor.images } };
}

/** How long after the last change the draft is checked. */
const CHECK_MS = 150;

/**
 * A draft, with the text it is made of, and what was shown of it. What a draft does not know of a button is only
 * in that text: undone once it is saved, it is made again of the one there was. `written` is the buttons that
 * text has, by their ids: only of those there can be a copy.
 */
type Moment = {
  template: EditTemplate;
  base: number;
  written: Written;
  chosen: string | null;
  page: string;
};

type Written = ReadonlyMap<string, EditButton>;

const writtenIn = ({ buttons }: EditTemplate): Written => new Map(buttons.map((button) => [button.id, button]));

/** A change: what there was before it and after it, each with the button it was made on. */
type Step = { before: Moment; after: Moment };

/**
 * What was saved a moment ago: `away`, when the panel shows another template; `copy`, in one of its own; and
 * `folder`, the name of the folder it is now, when it was a file alone: its title says nothing of it.
 */
type JustSaved = Pick<Saved, "notShown" | "still"> &
  Partial<Pick<Saved, "left" | "unchosen">> & { name: string; copy: boolean; folder?: string | null; away: boolean };

/**
 * Where what was copied comes from: the keys of its template, two if it was saved in a copy since, and what each page and
 * folder it leads to was called then, by the action that goes there; null for one without a name.
 */
export type CopiedFrom = { keys: (string | null)[]; places: Record<string, string | null> };

/** What each page and folder that `action` goes to is called in `template`, by the action that goes there. */
function placesOf(action: EditAction, template: EditTemplate): CopiedFrom["places"] {
  const steps = action.kind === "steps" || action.kind === "loop" ? action.steps : [action];
  return Object.fromEntries(
    steps.flatMap((step) => {
      const called = step.kind === "app" ? placeCalled(step.action, template) : undefined;
      return step.kind === "app" && called !== undefined ? [[step.action, called]] : [];
    }),
  );
}

/** The key a template has now, by the one it had before the changes were saved: a file alone may be a folder since then. */
export type KeyNow = (key: string) => string;

/** Why a folder was not added: the page in sight has no gap for the button that would open it. */
export type NoRoom = { why: "noRoomForFolder" };

/** Why a widget was not added: the page in sight has no gap for it. */
export type NoGapForWidget = { why: "noGapForWidget" };

export const isNoRoom = (refused: EditorState["refused"]): refused is NoRoom =>
  refused !== null && "why" in refused && refused.why === "noRoomForFolder";

export const isNoGapForWidget = (refused: EditorState["refused"]): refused is NoGapForWidget =>
  refused !== null && "why" in refused && refused.why === "noGapForWidget";

type EditorState = {
  /** What was opened: everything but the draft. */
  editor: Editor | null;
  /** The template as it is saved. */
  saved: EditTemplate | null;
  /** The draft. */
  template: EditTemplate | null;
  /** The number of the text the draft is made of, one of `Editor.bases`. */
  base: number;
  /** The buttons that text has, by their ids. */
  written: Written;
  /** The button chosen, by its id. */
  chosen: string | null;
  /** The page shown, by its `placeKey`. */
  page: string;
  /** What is beside the small panel: the card of the button chosen, or the pages. */
  pane: "button" | "pages";
  /** Whether the draft has something to save. */
  dirty: boolean;
  /** What is wrong with the draft, as Rust said last. */
  problem: EditProblem | null;
  /** What a gesture did, copied to be put in another place, also in another template; null for nothing yet. */
  copied: EditAction | null;
  /** The template it was copied from. */
  copiedFrom: CopiedFrom | null;
  /** Another number with each template that is opened: one that is saved in a folder or in a copy goes on with its own. */
  opened: number;
  /** Why the last thing asked was not done, until the next one: as Rust says it, or by its name in the texts. */
  refused: Told | NotDone | NoRoom | NoGapForWidget | null;
  /** Why the last picture chosen was put nowhere: what it was for is not in sight (`name` is that of its file), or as Rust says it. */
  notPut: { name: string } | Reason | null;
  /** The drawings of what was chosen and is not in `Editor.images` yet, by their `pictureKey`. */
  pictures: Record<string, EditorImage>;
  /** How the buttons of the draft look, as Rust said last. */
  looks: LooksDto | null;
  /** The draft `looks` is of: with another one, what is changed may look otherwise. */
  looksOf: EditTemplate | null;
  /** Whether the last time it was asked how they look it could not be said: `looks` is what there was before. */
  looksFailed: boolean;
  canUndo: boolean;
  canRedo: boolean;
  /** The template on the panel now. */
  onPanel: TemplateChoice | null;
  /** Whether the panel is off this computer: `onPanel` is what it will have when it is back. */
  isPanelOff: boolean;
  /** Whether what to do with the changes is being asked. */
  asking: boolean;
  /** The name of the folder the template would be, while it is asked whether to go on and it is saved in it; or null. */
  askingFolder: string | null;
  /** What was saved a moment ago, while nothing else has been done. */
  justSaved: JustSaved | null;
  /** Whether it was not saved because its file is another one now: it is read again or saved in a copy. */
  changedOutside: boolean;
  /** Whether the last save was left by half: what the files say is not what is taken for saved, and there is something to save. */
  halfSaved: boolean;
  saving: boolean;
  /** Why it was not opened or not saved. */
  error: Reason | null;
  /**
   * Opens the template on the panel, or opens it again as it is now. A draft with changes stays, and so
   * do the page and the button, if they are still there.
   */
  open(): Promise<void>;
  /** Reads which template the panel shows, and how the one opened is called now, with its draft as it is. */
  readPanel(): Promise<void>;
  /** Chooses a button, and shows its page. */
  choose(id: string): void;
  showPage(key: string): void;
  /**
   * Changes the draft: `fn` gives the new one. Two changes in a row with the same `join`, as the letters of
   * a name, are undone at once.
   */
  change(fn: (template: EditTemplate) => EditTemplate, options?: { join?: string }): void;
  /** Puts a new button there, without a name or an action, and chooses it. */
  add(place: EditPlace, row: number, col: number): void;
  /**
   * Takes a button away, unless it leaves a page empty or a folder that cannot be opened or left. If it is the only way
   * into a folder, `refused` says which: with it, it could go.
   */
  remove(id: string): Promise<void>;
  /** Puts a widget in the first gap of the page shown, measuring the CPU, and chooses it. Without a gap, `refused` says so. */
  addWidget(): void;
  showPane(pane: "button" | "pages"): void;
  /**
   * Adds a page at the end of those of the root or of `folder`, as large as the one shown, and shows it. In a folder it
   * has a way back, called as `words` says.
   */
  addPage(folder: string | null, words: { back: string }): void;
  /** Takes a page away with all that leads to it, unless something else is cut off without it. The only one stays. */
  removePage(place: EditPlace): Promise<void>;
  /** Puts a page before or after the one beside it. */
  movePage(place: EditPlace, by: -1 | 1): void;
  /** Calls a page so; with nothing, it has no name. */
  renamePage(place: EditPlace, name: string): void;
  /**
   * Adds a folder without a name, with a page as large as the one shown and its way back, called as `words` says, and in
   * the first gap of the one shown a button that opens it. Without a gap, nothing is added.
   */
  addFolder(words: { back: string }): void;
  /** Takes a folder away with all that is in it and all that leads to it, unless something else is cut off without it. */
  removeFolder(id: string): Promise<void>;
  /**
   * Calls a folder so, and with it the buttons whose tap opens it that were called the same before it was being written:
   * one it is called as only on the way keeps its name.
   */
  renameFolder(id: string, name: string): void;
  /** The name of a folder is no longer being written: what is written next is another change. */
  endRename(): void;
  /** What a folder does after one of its buttons. */
  setAfterPress(id: string, after: AfterPress): void;
  /** Puts the template on a theme of Plinth, null for the one it has without any; its own values stay over it. */
  setTheme(base: string | null): void;
  /** Takes away every value the template has over its theme. */
  dropOwnValues(): void;
  /** Puts a picture behind the whole panel, behind the pages or behind one of them, or takes away the one there is. */
  setBackground(of: BackgroundOf, image: Picture | null): void;
  /** Takes the only picture of the template there is behind the whole panel, or behind the pages. */
  moveBackground(to: "panel" | "pages"): void;
  copy(action: EditAction): void;
  sayNotPut(why: { name: string } | Reason | null): void;
  /** Keeps the drawing of a picture that was just chosen. */
  keepPicture(key: string, image: EditorImage): void;
  /** Takes a button to another spot, in the place of the one there if there is one, and chooses it. */
  move(id: string, to: Spot): Promise<void>;
  /** Takes it one cell further, which past the edge of its page does nothing. */
  nudge(id: string, by: { rows: number; cols: number }): Promise<void>;
  /** Gives a page that many rows and columns. */
  resize(place: EditPlace, rows: number, cols: number): void;
  /** Gives a button that size, from its first cell, and chooses it. */
  resizeButton(id: string, size: Size): void;
  /** Puts a copy of a button in the first gap for it, and chooses the copy. */
  duplicate(id: string): void;
  /**
   * What the state `face` of a button had for a name the last time it had none of its own in what was done:
   * `""` if it was empty, null if it was that of the button, and undefined if it always had one.
   */
  lastEmptyName(button: EditButton, face: number): string | null | undefined;
  /** `button`, or the one it is a copy of, in the text the draft is made of; none for a new one. */
  inText(button: EditButton): EditButton | undefined;
  /** Goes back to before the last change, with what was chosen then. */
  undo(): void;
  redo(): void;
  /** Leaves the draft as it is saved, which can be undone too. */
  discard(): void;
  /** Saves the draft; with `asCopy`, in a template of its own. Nothing is saved with a problem. */
  save(asCopy?: boolean): Promise<void>;
  /** Drops the draft and opens the template as its file is now. */
  readAgain(): Promise<void>;
  /** Lets the draft of the template `key`, which has been deleted, go with all that can be undone, and opens the one there is. */
  forgetTemplate(key: string): void;
  /**
   * Does `then`, which would lose the changes: with any, what to do with them is asked first. It is given the
   * keys as they are by then, since saving may have changed one.
   */
  leave(then: (now: KeyNow) => void): void;
  /** The answer to what `leave` asked. */
  answer(what: "save" | "discard" | "stay"): Promise<void>;
  /** The answer to whether the template can be the folder `askingFolder`. */
  answerFolder(yes: boolean): void;
};

/** The card of the button chosen is what is seen beside the small panel. */
const CARD = { pane: "button" } as const;

/** What the draft is without a template, and right after opening one. */
const UNTOUCHED = { dirty: false, problem: null, refused: null, canUndo: false, canRedo: false, changedOutside: false, halfSaved: false, error: null };

export const useEditorStore = create<EditorState>()((set, get) => {
  /** The last time it was opened: an older answer that comes later is not shown. */
  let opening = 0;
  let past: Step[] = [];
  let next: Step[] = [];
  /** The `join` of the last change, while nothing else has been done. */
  let joining: string | undefined;
  /** The last draft whose check was asked for: the answer to an older one says nothing of this. */
  let checking = 0;
  let timer: ReturnType<typeof setTimeout> | undefined;
  /** What waits for the answer of the user. */
  let after: ((now: KeyNow) => void) | null = null;
  /** The template that was made a folder of while that waited, by the keys it had and has. */
  let became: { from: string | null; to: string } | null = null;
  /** What waits for whether the template can be a folder. */
  let accepting: ((yes: boolean) => void) | null = null;
  /**
   * Each draft that was saved, with the text it was made of and how Rust reads it back (`read`): with another order of
   * its buttons, or with a least size its pages did not say. None of that is a change: done again, it is what was saved.
   */
  let sent: (Pick<Moment, "template" | "base"> & { read: EditTemplate })[] = [];
  /** Whether what is opened next is what was just saved here, whose changes can still be undone. */
  let isMine = false;
  /** Each text the draft can be made of, by its number, as it was opened. */
  const texts = new Map<number, EditTemplate>();

  /** What there was before each change: what is taken away can come back, with its id. */
  const undoable = () => past.map(({ before }) => before.template);
  const forget = () => {
    sent = [];
    past = [];
    next = [];
    joining = undefined;
    texts.clear();
    stopChecking();
  };
  const stopChecking = () => {
    checking += 1;
    clearTimeout(timer);
  };

  /** There is nothing left to ask: does what waited for it, once, with the keys as they are now. */
  const goOn = () => {
    const [then, renamed] = [after, became];
    after = null;
    became = null;
    set({ asking: false });
    then?.((key) => (key === renamed?.from ? renamed.to : key));
  };

  /** Asks Rust what is wrong with the draft, a moment after the last change. */
  const checkSoon = () => {
    stopChecking();
    const turn = checking;
    timer = setTimeout(async () => {
      const { editor, template, base } = get();
      if (editor === null || template === null) return;
      try {
        const problem = await panelApi.checkEdit(editor.key, editor.revision, base, template);
        if (turn === checking) set({ problem });
      } catch {
        // Saving checks it again, and says why.
      }
    }, CHECK_MS);
  };

  /** Shows `moment` as the draft. */
  const show = (moment: Moment) => {
    const { saved, changedOutside, halfSaved, error, problem } = get();
    const isSaved = (now: EditTemplate) =>
      sameTemplate(moment.template, now) ||
      sent.some(({ template, base, read }) => base === moment.base && sameTemplate(moment.template, template) && sameTemplate(read, now));
    const dirty = saved !== null && (halfSaved || !isSaved(saved));
    set({
      ...moment,
      dirty,
      canUndo: past.length > 0,
      canRedo: next.length > 0,
      justSaved: null,
      refused: null,
      notPut: null,
      // A file that is another one now is still so, whatever is changed: it is answered. And so is one that was left by half.
      ...(changedOutside || halfSaved ? { error } : { error: null }),
      ...((!dirty || (problem !== null && !isStill(problem, moment.template))) && { problem: null }),
    });
    if (dirty) return checkSoon();
    stopChecking();
    // Without changes, what is shown is the template on the panel.
    if (isElsewhere(get())) void get().open();
  };
  const now = (): Moment | null => {
    const { template, base, written, chosen, page } = get();
    return template === null ? null : { template, base, written, chosen, page };
  };
  /**
   * Whether `next`, made of the draft, leaves no page empty and no folder cut off, asking Rust. If it does,
   * it says so; and it is no longer wanted if the draft changed in the meantime.
   */
  const holdsTogether = async (next: EditTemplate): Promise<boolean> => {
    const { editor, template, base, saved, dirty } = get();
    if (editor === null || template === null) return false;
    // One that this leaves empty has to be said.
    const empty = emptyPages(template);
    const cutOff = async (one: EditTemplate) => {
      const problem = await panelApi.checkEdit(editor.key, editor.revision, base, finished(one, saved, empty));
      return problem !== null && CUT_OFF.includes(problem.reason) ? problem : null;
    };
    // What was cut off already is not of this change, nor hides what is.
    const beside = (one: EditTemplate) => (dirty ? mended(one, template, saved) : one);
    try {
      const problem = await cutOff(beside(next));
      const isNew = problem !== null && !(dirty && (await cutOff(beside(template)))?.message === problem.message);
      if (get().template !== template) return false;
      if (!isNew) return true;
      set({ refused: problem });
    } catch (e) {
      set({ refused: reasonOf(e) });
    }
    return false;
  };
  const pageOf = ({ place }: EditButton) => (place.kind === "page" ? { page: placeKey(place) } : {});
  /** Makes the draft what `moved` gave for the button `id`; or says why not, in its card, with its page in sight. */
  const take = async (id: string, result: ReturnType<typeof moved>) => {
    const { template } = get();
    const button = template?.buttons.find((one) => one.id === id);
    if (template === null || button === undefined) return;
    if ("why" in result) return set({ ...CARD, refused: result, chosen: id, ...pageOf(button) });
    if (sameTemplate(result.template, template)) return;
    if (await holdsTogether(result.template)) {
      const now = result.template.buttons.find((one) => one.id === id) ?? button;
      changeTo(result.template, id, pageOf(now));
      set(CARD);
    } else if (get().template === template) {
      set({ ...CARD, chosen: id, ...pageOf(button) });
    }
  };
  /** Makes `template` the draft, with `chosen` as its button, and `more` if they change: a step to undo. */
  const changeTo = (template: EditTemplate, chosen: string | null, more: Partial<Pick<Moment, "page" | "base" | "written">> = {}) => {
    const before = now();
    if (before === null) return;
    const after = { ...before, ...more, template, chosen };
    past.push({ before, after });
    next = [];
    joining = undefined;
    show(after);
  };
  /**
   * Takes `target` away with all that leads to it, unless Rust says that something else is cut off. If the page in sight
   * goes, the first one of those `beside` gives that is left is shown, or the first of all.
   */
  const takeAway = async (target: Target, beside: (left: EditTemplate) => (string | undefined)[]) => {
    const { template } = get();
    if (template === null) return;
    const result = leaving(template, target);
    if ("why" in result || !(await holdsTogether(result.template))) return;
    const left = result.template;
    const { page: shown, chosen } = get();
    const isLeft = (one: string | undefined) => left.pages.some((page) => placeKey(page.place) === one);
    const page = [shown, ...beside(left), placeKey(left.pages[0].place)].find(isLeft) ?? "";
    const stays = left.buttons.some(({ id }) => id === chosen);
    const first = inOrder(left).find((button) => placeKey(button.place) === page);
    changeTo(left, stays ? chosen : (first?.id ?? null), { page });
  };
  /**
   * Saves the draft. A template of a single file that has to be a folder is one only once the user has said yes to
   * its name, and Rust says it: if it has another one by then, it is asked again. Null if they said no.
   */
  const send = async (editor: Editor, base: number, template: EditTemplate, asCopy: boolean): Promise<Saved | null> => {
    let folder: string | null = null;
    for (;;) {
      try {
        return await panelApi.saveEdit(editor.key, editor.revision, base, template, asCopy, folder);
      } catch (e) {
        folder = (e as Partial<NotSaved>)?.becomesFolder ?? null;
        if (folder === null) throw e;
      }
      set({ askingFolder: folder });
      const isAccepted = await new Promise<boolean>((resolve) => {
        accepting = resolve;
      });
      if (!isAccepted) return null;
    }
  };
  /** Each new picture is its file from now on, wherever it is: in the draft, in what is saved and in what can be undone. */
  const settle = (pictures: Saved["pictures"]) => {
    if (Object.keys(pictures).length === 0) return;
    const one = (moment: Moment): Moment => ({ ...moment, template: settled(moment.template, pictures) });
    const all = (steps: Step[]) => steps.map(({ before, after }) => ({ before: one(before), after: one(after) }));
    past = all(past);
    next = all(next);
  };
  const readPanel = async () => {
    try {
      const { active, user, panelOff } = await panelApi.listTemplates();
      set({ onPanel: active, isPanelOff: panelOff });
      const { editor } = get();
      // One that does not load has it marked in the list, and is not on the panel.
      const listed = [active, ...user].find((one) => one !== null && one.key === editor?.key && one.problem == null);
      if (editor !== null && listed != null && listed.label !== editor.label) set({ editor: { ...editor, label: listed.label } });
    } catch {
      // Without an answer nothing is said of it.
    }
  };
  /** How the copy of one of Plinth would be called now: another may have been given that title since it was opened. */
  const readCopyName = async () => {
    const before = get().editor;
    if (before === null || before.own) return;
    try {
      // Only asked for: opening the one on the panel would take this one away from those Rust keeps.
      const copyName = await panelApi.copyNameOf(before.key);
      const { editor } = get();
      if (editor !== null && !editor.own && editor.key === before.key) set({ editor: { ...editor, copyName } });
    } catch {
      // Saving says why.
    }
  };

  return {
    editor: null,
    saved: null,
    template: null,
    base: 0,
    written: new Map(),
    chosen: null,
    page: "",
    pane: "button",
    onPanel: null,
    isPanelOff: false,
    asking: false,
    askingFolder: null,
    justSaved: null,
    saving: false,
    copied: null,
    copiedFrom: null,
    opened: 0,
    notPut: null,
    pictures: {},
    looks: null,
    looksOf: null,
    looksFailed: false,
    ...UNTOUCHED,
    readPanel,

    async open() {
      const turn = ++opening;
      void readPanel();
      const isLate = () => turn !== opening || get().dirty || get().saving;
      // What the panel shows now may change what is wrong with the draft: its size, or its lock.
      if (get().dirty) {
        checkSoon();
        void readCopyName();
        // And how its widgets look, and whether they are on: the user may have changed it in the plugins.
        if (get().template?.buttons.some(({ widget }) => widget != null)) askLooks(get());
      }
      if (isLate()) return;
      try {
        const opened = await panelApi.openEditor();
        // It was changed while it was being read.
        if (isLate()) return;
        const { chosen, page, justSaved, editor: before, saved, template: draft } = get();
        const isSame = before !== null && before.key === opened.key;
        // Nobody else has written it: what it was before can still be gone back to.
        const goesOn = isSame && opened.bases.includes(before.revision);
        const editor = withImagesOf(goesOn ? before.images : {}, opened);
        const { template } = editor;
        const isAsItWas = isSame && saved !== null && sameTemplate(saved, template);
        // What was done can still be undone, if it is what it was done to.
        const isWhatIDid = isSame && isMine && draft !== null && saysTheSame(draft, template);
        if (!goesOn || (!isAsItWas && !isWhatIDid)) forget();
        else sent = sent.map((one) => (one.read === saved ? { ...one, read: template } : one));
        isMine = false;
        texts.set(editor.revision, template);
        const pages = pageTabs(template);
        const kept = isSame && pages.some(({ key }) => key === page) ? page : (pages[0]?.key ?? "");
        const stays = isSame && template.buttons.some(({ id }) => id === chosen);
        const first = inOrder(template).find(({ place }) => placeKey(place) === kept);
        set({
          ...UNTOUCHED,
          ...(!isSame && { opened: get().opened + 1 }),
          editor,
          saved: template,
          template,
          base: editor.revision,
          written: writtenIn(template),
          page: kept,
          chosen: stays ? chosen : (first?.id ?? null),
          canUndo: past.length > 0,
          canRedo: next.length > 0,
          justSaved: isSame || justSaved?.away === true ? justSaved : null,
          // Those of another template say nothing of this one.
          ...(!isSame && { looks: null, looksOf: null, looksFailed: false }),
        });
      } catch (e) {
        if (turn === opening) set({ error: reasonOf(e) });
      }
    },

    choose(id) {
      const button = get().template?.buttons.find((one) => one.id === id);
      if (button === undefined) return;
      joining = undefined;
      set({ ...CARD, chosen: id, refused: null, notPut: null, ...(button.place.kind === "page" && { page: placeKey(button.place) }) });
    },

    showPage(key) {
      set({ page: key });
    },

    change(fn, { join } = {}) {
      const before = now();
      if (before === null) return;
      const was = new Map(before.template.buttons.map((button) => [button.id, button]));
      const changed = fn(before.template);
      // What a button does in its other languages goes with what it did in this one, or not.
      const buttons = changed.buttons.map((button) => {
        const old = was.get(button.id);
        if (button === old) return button;
        const { written } = before;
        return withItsLanguages(button, written.get(button.id) ?? written.get(button.copyOf ?? "") ?? old, changed);
      });
      const template = { ...changed, buttons };
      if (sameTemplate(template, before.template)) return;
      const after = { ...before, template };
      const beforeIt = joining;
      const last = past.at(-1);
      next = [];
      joining = join;
      if (join === undefined || join !== beforeIt || last === undefined) past.push({ before, after });
      else if (sameTemplate(last.before.template, template)) {
        // Put back as it was, it is no change: what comes next is another one.
        past.pop();
        joining = undefined;
      } else last.after = after;
      show(after);
    },

    add(place, row, col) {
      const { template, saved } = get();
      if (template === null) return;
      const button = newButton(freshId(template, saved, ...undoable()), place, row, col);
      changeTo({ ...template, buttons: [...template.buttons, button] }, button.id);
      set(CARD);
    },

    addWidget() {
      const { editor, template, saved, page: shown } = get();
      const [card] = editor?.widgets ?? [];
      const page = template?.pages.find(({ place }) => placeKey(place) === shown);
      if (template === null || page === undefined || card === undefined) return;
      const [gap] = freeCells(template, page);
      if (gap === undefined) return set({ refused: { why: "noGapForWidget" } });
      const button = { ...newButton(freshId(template, saved, ...undoable()), page.place, ...gap), ...newWidget(card) };
      changeTo({ ...template, buttons: [...template.buttons, button] }, button.id);
      set(CARD);
    },

    async remove(id) {
      const { template } = get();
      const gone = template?.buttons.find((button) => button.id === id);
      if (template === null || gone === undefined) return;
      const without = { ...template, buttons: template.buttons.filter((button) => button !== gone) };
      if (!(await holdsTogether(without))) {
        const { refused, template: now } = get();
        const isWayIn = now === template && refused !== null && "reason" in refused && refused.reason === "no-way-in";
        const folder = onlyOpenedBy(template, gone)?.id;
        if (isWayIn && folder !== undefined) set({ refused: { ...refused, folder } });
        return;
      }
      const place = placeKey(gone.place);
      const left = inOrder(without).filter((button) => placeKey(button.place) === place);
      const next = left.find(({ row, col }) => row > gone.row || (row === gone.row && col > gone.col)) ?? left.at(-1);
      const chosen = next ?? inOrder(without)[0];
      changeTo(without, chosen?.id ?? null, chosen && pageOf(chosen));
    },

    showPane(pane) {
      set({ pane, refused: null, notPut: null });
    },

    addPage(folder, { back }) {
      const { template, saved, page: shown } = get();
      const like = template?.pages.find(({ place }) => placeKey(place) === shown) ?? template?.pages[0];
      if (template === null || like === undefined) return;
      const id = freshPlaceId("page", template, saved, ...undoable());
      const place: EditPlace = { kind: "page", folder, page: id };
      const page: EditPage = { place, name: null, nameLanguage: null, rows: like.rows, cols: like.cols, minRows: 0, minCols: 0, background: null };
      const last = template.pages.map((one) => inDeck(one.place, folder)).lastIndexOf(true);
      const pages = [...template.pages.slice(0, last + 1), page, ...template.pages.slice(last + 1)];
      const wayBack: EditButton[] =
        folder === null
          ? []
          : [{ ...newButton(freshId(template, saved, ...undoable()), place, 0, 0), label: back, tap: { kind: "app", action: "app.back" } }];
      changeTo({ ...template, pages, buttons: [...template.buttons, ...wayBack] }, wayBack[0]?.id ?? null, { page: placeKey(place) });
      set({ pane: "pages" });
    },

    async removePage(place) {
      const { template } = get();
      const key = placeKey(place);
      const at = template?.pages.findIndex((page) => placeKey(page.place) === key) ?? -1;
      if (template === null || at === -1) return;
      // The one after it among those of its place, or the one before.
      const folder = place.kind === "page" ? place.folder : null;
      const before = template.pages.slice(0, at).filter((page) => inDeck(page.place, folder)).length;
      await takeAway({ page: place }, (left) => {
        const beside = left.pages.filter((page) => inDeck(page.place, folder)).map((page) => placeKey(page.place));
        return [beside[before], beside.at(-1)];
      });
    },

    movePage(place, by) {
      const key = placeKey(place);
      get().change((template) => {
        const folder = place.kind === "page" ? place.folder : null;
        // Where those of its place are among all the pages.
        const deck = template.pages.flatMap((page, at) => (inDeck(page.place, folder) ? [at] : []));
        const at = deck.findIndex((index) => placeKey(template.pages[index].place) === key);
        const [from, to] = [deck[at], deck[at + by]];
        if (from === undefined || to === undefined) return template;
        const pages = [...template.pages];
        [pages[from], pages[to]] = [pages[to], pages[from]];
        return { ...template, pages };
      });
    },

    renamePage(place, name) {
      const key = placeKey(place);
      const written = name.trim() === "" ? null : name;
      get().change(
        (template) => ({
          ...template,
          pages: template.pages.map((page) => (placeKey(page.place) === key ? { ...page, name: written } : page)),
        }),
        { join: `page-name:${key}` },
      );
    },

    addFolder({ back }) {
      const { template, saved, page: shown } = get();
      const like = template?.pages.find(({ place }) => placeKey(place) === shown) ?? template?.pages[0];
      if (template === null || like === undefined || like.place.kind !== "page") return;
      const [gap] = freeCells(template, like);
      if (gap === undefined) return set({ refused: { why: "noRoomForFolder" } });
      const known = [template, saved, ...undoable()];
      const id = freshPlaceId("folder", ...known);
      const folder: EditFolder = { id, name: null, nameLanguage: null, afterPress: "close", parent: like.place.folder };
      const place: EditPlace = { kind: "page", folder: id, page: freshPlaceId("page", ...known) };
      const page: EditPage = { place, name: null, nameLanguage: null, rows: like.rows, cols: like.cols, minRows: 0, minCols: 0, background: null };
      const wayBack: EditButton = { ...newButton(freshId(...known), place, 0, 0), label: back, tap: { kind: "app", action: "app.back" } };
      const withIt = { ...template, folders: [...template.folders, folder], pages: [...template.pages, page], buttons: [...template.buttons, wayBack] };
      // Without a name, as the folder: they are given it at once.
      const opens: EditButton = { ...newButton(freshId(withIt, ...known), like.place, ...gap), tap: toFolder(id) };
      changeTo({ ...withIt, buttons: [...withIt.buttons, opens] }, wayBack.id, { page: placeKey(place) });
      set({ pane: "pages" });
    },

    async removeFolder(id) {
      const { template } = get();
      if (template === null || !template.folders.some((folder) => folder.id === id)) return;
      // The page it was under, or the first one.
      const under = inOrder(template).find((button) => button.place.kind === "page" && opensFolder(button, id));
      await takeAway({ folder: id }, () => [under && placeKey(under.place)]);
    },

    renameFolder(id, name) {
      const written = name.trim() === "" ? null : name;
      const join = `folder-name:${id}`;
      // As it was before the first letter: with the others, two names can be the same on the way.
      const before = join === joining ? past.at(-1)?.before.template : get().template;
      const was = before?.folders.find((folder) => folder.id === id);
      if (before == null || was === undefined) return;
      const opens = before.buttons.filter(({ tap, label }) => same(tap, toFolder(id)) && label === (was.name ?? ""));
      const follow = new Set(opens.map((button) => button.id));
      get().change(
        (template) => ({
          ...template,
          folders: template.folders.map((folder) => (folder.id === id ? { ...folder, name: written } : folder)),
          buttons: template.buttons.map((button) => (follow.has(button.id) ? { ...button, label: written ?? "" } : button)),
        }),
        { join },
      );
    },

    endRename() {
      joining = undefined;
    },

    setAfterPress(id, afterPress) {
      get().change((template) => ({
        ...template,
        folders: template.folders.map((folder) => (folder.id === id ? { ...folder, afterPress } : folder)),
      }));
    },

    setTheme(base) {
      get().change((template) => ({ ...template, theme: { ...template.theme, base } }));
    },

    dropOwnValues() {
      get().change((template) => ({ ...template, theme: { ...template.theme, own: 0 } }));
    },

    setBackground(of, image) {
      get().change((template) => {
        if (of === "panel") return { ...template, panelBackground: image };
        if (of === "pages") return { ...template, background: image };
        const key = placeKey(of);
        const pages = template.pages.map((page) => (placeKey(page.place) === key ? { ...page, background: image } : page));
        return { ...template, pages };
      });
    },

    moveBackground(to) {
      get().change((template) => {
        const { panelBackground, background } = template;
        // With the two, one would go over the other.
        if (panelBackground !== null && background !== null) return template;
        const image = panelBackground ?? background;
        return { ...template, background: to === "pages" ? image : null, panelBackground: to === "panel" ? image : null };
      });
    },

    copy(action) {
      const { editor, template } = get();
      set({ copied: action, copiedFrom: editor && template && { keys: [editor.key], places: placesOf(action, template) } });
    },

    sayNotPut(notPut) {
      set({ notPut });
    },

    keepPicture(key, image) {
      set(({ pictures }) => ({ pictures: { ...pictures, [key]: image } }));
    },

    async move(id, to) {
      const { editor, template } = get();
      if (editor !== null && template !== null) await take(id, moved(template, id, to, editor.maxSidebar));
    },

    async nudge(id, by) {
      const { editor, template } = get();
      const button = template?.buttons.find((one) => one.id === id);
      if (editor === null || template === null || button === undefined) return;
      const result = nudged(template, button, by, editor.maxSidebar);
      if (result !== null) await take(id, result);
    },

    resize(place, rows, cols) {
      const key = placeKey(place);
      get().change((template) => ({
        ...template,
        pages: template.pages.map((page) => (placeKey(page.place) === key ? { ...page, rows, cols } : page)),
      }));
    },

    resizeButton(id, size) {
      const { template } = get();
      const button = template?.buttons.find((one) => one.id === id);
      if (template === null || button === undefined) return;
      const result = resized(template, id, size);
      if ("why" in result) set({ ...CARD, refused: result, chosen: id, ...pageOf(button) });
      else if (sameTemplate(result.template, template)) get().choose(id);
      else {
        changeTo(result.template, id, pageOf(button));
        set(CARD);
      }
    },

    duplicate(id) {
      const { editor, template, saved, written } = get();
      const button = template?.buttons.find((one) => one.id === id);
      if (editor === null || template === null || button === undefined) return;
      const newId = freshId(template, saved, ...undoable());
      const result = duplicated(template, id, newId, editor.maxSidebar);
      if ("why" in result) return set({ ...CARD, refused: result, chosen: id, ...pageOf(button) });
      // It is written from the text the draft is made of: with neither of the two there, it is a new one.
      const copyOf = [id, button.copyOf].find((one) => one !== null && written.has(one)) ?? null;
      changeTo(changeButton(result.template, newId, (copy) => ({ ...copy, copyOf })), newId, pageOf(button));
      set(CARD);
    },

    lastEmptyName(now, face) {
      // How the lock is while it is on goes with the last thing it has: its name was that of the button.
      const isGone = (one: EditButton) => isPanelToggle(one.tap) && one.faces[face] === undefined;
      if (isGone(now)) return null;
      const { id, copyOf } = now;
      for (const { before } of [...past].reverse()) {
        const { buttons } = before.template;
        const button = buttons.find((one) => one.id === id) ?? buttons.find((one) => one.id === copyOf);
        if (button !== undefined && isGone(button)) return null;
        const label = button?.faces[face]?.label;
        if (label === "" || label === null) return label;
      }
      return undefined;
    },

    inText({ id, copyOf }) {
      const buttons = texts.get(get().base)?.buttons;
      return buttons?.find((one) => one.id === id) ?? buttons?.find((one) => one.id === copyOf);
    },

    undo() {
      const step = past.pop();
      if (step === undefined) return;
      next.push(step);
      joining = undefined;
      show(step.before);
    },

    redo() {
      const step = next.pop();
      if (step === undefined) return;
      past.push(step);
      joining = undefined;
      show(step.after);
    },

    discard() {
      const { saved, editor, template, chosen, page } = get();
      if (saved === null || editor === null || template === null) return;
      if (get().halfSaved) {
        // What there is without the changes is what the files say, and not what was saved before.
        forget();
        set({ ...UNTOUCHED, template: saved });
        void get().open();
        return;
      }
      if (sameTemplate(saved, template)) return;
      const stays = saved.buttons.some(({ id }) => id === chosen);
      // The page shown may be a new one.
      const pages = saved.pages.map(({ place }) => placeKey(place));
      const shown = pages.includes(page) ? page : (pages[0] ?? "");
      const first = inOrder(saved).find(({ place }) => placeKey(place) === shown);
      changeTo(saved, stays ? chosen : (first?.id ?? null), { page: shown, base: editor.revision, written: writtenIn(saved) });
    },

    async readAgain() {
      const { saved } = get();
      try {
        // A file that cannot be read now loses nothing: what was changed can still go to a copy.
        await panelApi.openEditor();
      } catch (e) {
        return set({ error: reasonOf(e) });
      }
      forget();
      set({ ...UNTOUCHED, template: saved });
      await get().open();
    },

    async save(asCopy = false) {
      const { editor, template, base, saving, problem } = get();
      if (editor === null || template === null || saving || problem !== null) return;
      joining = undefined;
      // What was being read is what there was before.
      opening += 1;
      set({ saving: true, error: null, changedOutside: false });
      // It may be deleted meanwhile: what comes of saving it is of no template there is.
      let itsKey = editor.key;
      const isGone = () => get().editor?.key !== itsKey;
      try {
        const done = await send(editor, base, template, asCopy);
        // They said no: it is all as it was.
        if (done === null || isGone()) return;
        const { key, label, revision, notShown, still, left, pictures } = done;
        settle(pictures);
        const { onPanel, template: now, pictures: drawings, editor: opened, copiedFrom } = get();
        const saved = settled(template, pictures);
        sent.push({ template: saved, base, read: saved });
        const draft = now && settled(now, pictures);
        const files = Object.entries(pictures).flatMap(([id, path]) => {
          const drawing = drawings[`new:${id}`];
          return drawing === undefined ? [] : [[path, drawing] as const];
        });
        const isAnother = key !== editor.key;
        const isFolder = isAnother && editor.own && !asCopy;
        if (isFolder) became = { from: editor.key, to: key };
        itsKey = key;
        // What was copied of the file is of the folder now, and of one that is copied, of the two.
        const keysNow = (one: string | null) => (one !== editor.key || !isAnother ? [one] : isFolder ? [key] : [one, key]);
        set({
          ...(copiedFrom !== null && { copiedFrom: { ...copiedFrom, keys: copiedFrom.keys.flatMap(keysNow) } }),
          editor: {
            ...editor,
            // What fits may be of a newer draft by now.
            ...opened,
            key,
            label,
            revision,
            own: true,
            copyName: null,
            images: { ...editor.images, ...Object.fromEntries(files) },
          },
          saved,
          template: draft,
          dirty: draft !== null && !sameTemplate(draft, saved),
          halfSaved: false,
          justSaved: {
            name: nameOfTemplate(label),
            copy: isAnother && !isFolder,
            folder: isFolder ? nameOfTemplate(key) : null,
            notShown,
            still,
            left,
            unchosen: done.unchosen ?? null,
            // The panel may have been asked already what it shows: what was just saved, by its new name.
            away: isElsewhere({ editor, onPanel }) && onPanel?.key !== key,
          },
        });
      } catch (e) {
        const { changed, halfSaved } = (e ?? {}) as Partial<NotSaved>;
        if (!isGone()) set({ error: reasonOf(e), changedOutside: changed === true, halfSaved: halfSaved === true || get().halfSaved });
      } finally {
        accepting = null;
        set({ saving: false, askingFolder: null });
        // Nothing was opened in its place while it was being saved.
        if (get().editor === null) void get().open();
        // Of one that is gone there is nothing to ask.
        if (isGone() && !get().dirty) goOn();
      }
      if (get().error !== null) return;
      // Leaving was asked meanwhile, and there may be nothing left to ask.
      if (!get().dirty) set({ asking: false });
      // Without changes, what is shown is the template on the panel.
      isMine = true;
      await get().open();
      if (get().dirty) return set({ asking: after !== null });
      goOn();
    },

    forgetTemplate(key) {
      // Another one with its name would not be it.
      const { copiedFrom } = get();
      if (copiedFrom !== null) set({ copiedFrom: { ...copiedFrom, keys: copiedFrom.keys.filter((one) => one !== key) } });
      if (get().editor?.key !== key) return;
      forget();
      isMine = false;
      set({ ...UNTOUCHED, editor: null, saved: null, template: null, base: 0, written: new Map(), chosen: null, page: "", justSaved: null });
      // Whether it can be a folder is not asked any more, and nobody has to say what to do with its changes.
      get().answerFolder(false);
      if (get().asking && !get().saving) void get().answer("discard");
      void get().open();
    },

    leave(then) {
      if (!get().dirty) return then((key) => key);
      after = then;
      // It is asked by the keys there are now.
      became = null;
      set({ asking: true });
    },

    async answer(what) {
      // What is being saved is not let go any more: what waits goes on once it is saved.
      if (what === "discard" && get().saving) return;
      if (what === "save") {
        await get().save();
        // It says why at the foot, and the question goes: there is something to mend.
        if (get().dirty) {
          after = null;
          became = null;
          set({ asking: false });
          return;
        }
      } else if (what === "discard") {
        get().discard();
      }
      if (what === "stay") after = null;
      goOn();
    },

    answerFolder(yes) {
      // The question stays until it is saved, and is answered once.
      const answer = accepting;
      accepting = null;
      answer?.(yes);
    },
  };
});

/** The last time it was asked how the buttons look, and the last one whose answer is shown. */
let asked = 0;
let answered = 0;
/** The last one that failed. */
let failed = 0;
// One that comes after the answer to a newer one is not shown, and one that fails leaves what there was, and it is said.
function askLooks({ template, editor, base }: Pick<EditorState, "template" | "editor" | "base">): void {
  const turn = ++asked;
  if (template === null || editor === null) return;
  panelApi
    .lookEdit(editor.key, editor.revision, base, template)
    .then(({ room, ...looks }) => {
      if (turn <= answered) return;
      answered = turn;
      const off = looks.widgetsOff ?? [];
      // What fits is of the theme of the draft, as its colours are; and a widget may be off since it was opened.
      useEditorStore.setState(({ editor: now }) => ({
        looks,
        looksOf: template,
        looksFailed: failed > turn,
        ...(now !== null && { editor: { ...now, ...room, widgets: now.widgets.map((card) => ({ ...card, on: !off.includes(card.id) })) } }),
      }));
    })
    .catch(() => {
      if (turn <= answered) return;
      failed = Math.max(failed, turn);
      useEditorStore.setState({ looksFailed: true });
    });
}

// They are asked of each draft.
useEditorStore.subscribe((now, before) => {
  if (now.template === before.template) return;
  // What was asked of another template is not waited for any more.
  if (now.editor?.key !== before.editor?.key) answered = asked;
  askLooks(now);
});

// Closing, quitting and another template ask first while there is something to save.
useEditorStore.subscribe(({ dirty }, before) => {
  if (dirty !== before.dirty) void panelApi.editorUnsaved(dirty).catch(() => {});
});

/** Whether how `button` looks is of before the last change, and what it looks like now is still to come. */
export function isLookPending(
  { looksOf, looksFailed, template, editor }: Pick<EditorState, "looksOf" | "looksFailed" | "template" | "editor">,
  button: EditButton,
): boolean {
  if (looksOf === null || looksFailed || looksOf === template) return false;
  const colours = ({ tap, look, shows, faces, widget = null }: EditButton) => [tap, look, shows, faces, widget && inOneOrder(widget)];
  // Another theme is another look for all of them.
  if (template !== null && !same(looksOf.theme, template.theme)) return true;
  const before = looksOf.buttons.find(({ id }) => id === button.id);
  if (before === undefined || !same(colours(before), colours(button))) return true;
  // What the template changes of its look is of every key with it.
  const { widget } = button;
  const card = widget == null ? undefined : cardOf(editor?.widgets ?? [], widget);
  const look = widget == null || card === undefined ? undefined : lookOfWidget(card, widget);
  if (template === null || card === undefined || look === undefined) return false;
  const its = (one: EditTemplate) => looksInOneOrder({ [card.id]: { [look.id]: partsOf(one, card, look) } });
  return !same(its(looksOf), its(template));
}

/** Whether the panel shows another template than the one that is changed. */
export const isElsewhere = ({ editor, onPanel }: Pick<EditorState, "editor" | "onPanel">): boolean =>
  editor !== null && onPanel !== null && onPanel.key !== editor.key;

/** The name of a template as people call it, without the mark of a folder. */
export function nameOfTemplate(label: string): string {
  return label.replace(/\/$/, "");
}

/** `template` with `fn` done to the button `id`. */
export function changeButton(
  template: EditTemplate,
  id: string,
  fn: (button: EditButton) => EditButton,
): EditTemplate {
  return { ...template, buttons: template.buttons.map((button) => (button.id === id ? fn(button) : button)) };
}
