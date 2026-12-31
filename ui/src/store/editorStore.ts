import { create } from "zustand";

import * as panelApi from "../adapters/panelApi";
import {
  type EditAction,
  type EditButton,
  type EditFolder,
  type EditPage,
  type EditPlace,
  type Editor,
  type EditorImage,
  type EditProblem,
  type EditTemplate,
  type LooksDto,
  type NotSaved,
  type Reason,
  reasonOf,
  type Saved,
  type TemplateChoice,
} from "../adapters/panelApi";
import { duplicated, moved, nudged, type NotDone, resized, type Size, type Spot } from "../buttonPlaces";
import { NO_LOOK, settled } from "../look";
import { freshPlaceId, leaving } from "../pagePlaces";

/** A place as a text, to compare it. */
export function placeKey(place: EditPlace): string {
  return place.kind === "sidebar" ? "sidebar" : `${place.folder ?? ""}/${place.page}`;
}

/** Whether a place is a page of `folder`, null for the root. */
const inDeck = (place: EditPlace, folder: string | null): boolean => place.kind === "page" && place.folder === folder;

const nameOf = (folder: EditFolder) => folder.name ?? folder.id;

/** The name of a folder after those it is inside: `Raid › Bosses`. */
export function folderPath(template: EditTemplate, id: string): string {
  const path: EditFolder[] = [];
  let next: string | null = id;
  while (next !== null) {
    const folder = template.folders.find((one) => one.id === next);
    // Two folders can open each other.
    if (folder === undefined || path.includes(folder)) break;
    path.unshift(folder);
    next = folder.parent;
  }
  return path.length === 0 ? id : path.map(nameOf).join(" › ");
}

/** The name of a page among those of its folder, or its number without one. */
export function pageName(template: EditTemplate, folder: string | null, page: string): string {
  const deck = template.pages.filter(({ place }) => place.kind === "page" && place.folder === folder);
  const at = deck.findIndex(({ place }) => place.kind === "page" && place.page === page);
  return at === -1 ? page : (deck[at].name ?? String(at + 1));
}

/** Every page as its tab names it, those of a folder with their path. */
export function pageTabs(template: EditTemplate): { key: string; name: string }[] {
  return template.pages.flatMap(({ place }) => {
    if (place.kind !== "page") return [];
    const name = pageName(template, place.folder, place.page);
    return [
      {
        key: placeKey(place),
        name: place.folder === null ? name : `${folderPath(template, place.folder)} › ${name}`,
      },
    ];
  });
}

/**
 * `reason` with the page it is of by the name its tab has, which is all that people know of it: Rust says a page
 * without a name by its id. Of a page without buttons it says nothing else between accents.
 */
export function asSeen(template: EditTemplate, reason: Reason & Partial<Pick<EditProblem, "reason" | "place">>): Reason {
  const { place } = reason;
  const tab = place == null ? undefined : pageTabs(template).find(({ key }) => key === placeKey(place));
  if (tab === undefined) return reason;
  if (reason.reason === "empty-page") return { ...reason, message: reason.message.replace(/`.*`/, () => `\`${tab.name}\``) };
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
const CUT_OFF = ["no-way-in", "no-way-out", "empty-page"];

const A_KEY: EditAction = { kind: "keys", keys: ["a"] };

/** Only where `action` goes, if it is a macro: how long it takes, or ending in a wait, is not looked at. */
function whereItGoes(action: EditAction | null): EditAction | null {
  if (action?.kind !== "steps" && action?.kind !== "loop") return action;
  const steps = action.steps.filter(({ kind }) => kind === "app");
  return steps.length === 0 ? A_KEY : { kind: "steps", steps };
}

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

/**
 * `template` with what its new buttons lack, with something in its new pages and without what may be wrong with
 * the macros that are not as in `saved`, so that a folder cut off is not hidden behind them.
 */
function finished(template: EditTemplate, saved: EditTemplate | null): EditTemplate {
  const old = new Map(saved?.buttons.map((button) => [button.id, JSON.stringify(button)]));
  const buttons = template.buttons.map((button) => {
    if (old.get(button.id) === JSON.stringify(button)) return button;
    return {
      ...button,
      label: button.label.trim() === "" ? button.id : button.label,
      tap: whereItGoes(button.tap) ?? (button.shows ? null : A_KEY),
      longPress: whereItGoes(button.longPress),
      doubleTap: whereItGoes(button.doubleTap),
    };
  });
  const isIn = (one: EditTemplate, key: string) => one.pages.some(({ place }) => placeKey(place) === key);
  for (const { place } of template.pages) {
    const key = placeKey(place);
    if ((saved !== null && isIn(saved, key)) || buttons.some((button) => placeKey(button.place) === key)) continue;
    const id = freshId({ ...template, buttons }, saved);
    buttons.push({ ...newButton(id, place, 0, 0), label: id, tap: A_KEY });
  }
  return { ...template, buttons };
}

const same = <T>(a: T, b: T) => a === b || JSON.stringify(a) === JSON.stringify(b);

/** Whether two templates are the same. What a button is a copy of is no change: once saved, it is one like the others. */
function sameTemplate(a: EditTemplate, b: EditTemplate): boolean {
  const bare = (template: EditTemplate) => ({
    ...template,
    buttons: template.buttons.map((button) => ({ ...button, copyOf: null })),
  });
  return a === b || same(bare(a), bare(b));
}

/** Whether what is in both is called the same: opened again in another language, it is not. */
function saysTheSame(a: EditTemplate, b: EditTemplate): boolean {
  const said = new Map(a.buttons.map(({ id, label }) => [id, label]));
  return (
    b.buttons.every(({ id, label }) => (said.get(id) ?? label) === label) &&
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
  written: ReadonlySet<string>;
  chosen: string | null;
  page: string;
};

const idsOf = ({ buttons }: EditTemplate): ReadonlySet<string> => new Set(buttons.map(({ id }) => id));

/** A change: what there was before it and after it, each with the button it was made on. */
type Step = { before: Moment; after: Moment };

/**
 * What was saved a moment ago: `away`, when the panel shows another template; `copy`, in one of its own; and
 * `folder`, the name of the folder it is now, when it was a file alone: its title says nothing of it.
 */
type JustSaved = Pick<Saved, "notShown" | "still"> &
  Partial<Pick<Saved, "left">> & { name: string; copy: boolean; folder?: string | null; away: boolean };

/** The key a template has now, by the one it had before the changes were saved: a file alone may be a folder since then. */
export type KeyNow = (key: string) => string;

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
  written: ReadonlySet<string>;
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
  /** Why the last thing asked was not done, until the next one: as Rust says it, or by its name in the texts. */
  refused: Reason | NotDone | null;
  /** The drawings of what was chosen and is not in `Editor.images` yet, by their `pictureKey`. */
  pictures: Record<string, EditorImage>;
  /** How the buttons of the draft look, as Rust said last. */
  looks: LooksDto | null;
  canUndo: boolean;
  canRedo: boolean;
  /** The template on the panel now. */
  onPanel: TemplateChoice | null;
  /** Whether what to do with the changes is being asked. */
  asking: boolean;
  /** The name of the folder the template would be, while it is asked whether to go on and it is saved in it; or null. */
  askingFolder: string | null;
  /** What was saved a moment ago, while nothing else has been done. */
  justSaved: JustSaved | null;
  /** Whether it was not saved because its file is another one now: it is read again or saved in a copy. */
  changedOutside: boolean;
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
  /** Takes a button away, unless it leaves a page empty or a folder that cannot be opened or left. */
  remove(id: string): Promise<void>;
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
  copy(action: EditAction): void;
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
const UNTOUCHED = { dirty: false, problem: null, refused: null, canUndo: false, canRedo: false, changedOutside: false, error: null };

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
  /** The template that the last save made a folder of, by the keys it had and has. */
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

  /** What there was before each change: what is taken away can come back, with its id. */
  const undoable = () => past.map(({ before }) => before.template);
  const forget = () => {
    sent = [];
    past = [];
    next = [];
    joining = undefined;
    stopChecking();
  };
  const stopChecking = () => {
    checking += 1;
    clearTimeout(timer);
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
    const { saved, changedOutside, error } = get();
    const isSaved = (now: EditTemplate) =>
      sameTemplate(moment.template, now) ||
      sent.some(({ template, base, read }) => base === moment.base && sameTemplate(moment.template, template) && sameTemplate(read, now));
    const dirty = saved !== null && !isSaved(saved);
    set({
      ...moment,
      dirty,
      canUndo: past.length > 0,
      canRedo: next.length > 0,
      justSaved: null,
      refused: null,
      // A file that is another one now is still so, whatever is changed: it is answered.
      ...(changedOutside ? { error } : { error: null }),
      ...(!dirty && { problem: null }),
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
    const cutOff = async (one: EditTemplate) => {
      const problem = await panelApi.checkEdit(editor.key, editor.revision, base, finished(one, saved));
      return problem !== null && CUT_OFF.includes(problem.reason) ? problem : null;
    };
    try {
      const problem = await cutOff(next);
      // What was cut off already is not of this change.
      const isNew = problem !== null && !(dirty && (await cutOff(template))?.message === problem.message);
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
      const { active, user } = await panelApi.listTemplates();
      set({ onPanel: active });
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
    written: new Set(),
    chosen: null,
    page: "",
    pane: "button",
    onPanel: null,
    asking: false,
    askingFolder: null,
    justSaved: null,
    saving: false,
    copied: null,
    pictures: {},
    looks: null,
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
        const pages = pageTabs(template);
        const kept = isSame && pages.some(({ key }) => key === page) ? page : (pages[0]?.key ?? "");
        const stays = isSame && template.buttons.some(({ id }) => id === chosen);
        const first = inOrder(template).find(({ place }) => placeKey(place) === kept);
        set({
          ...UNTOUCHED,
          editor,
          saved: template,
          template,
          base: editor.revision,
          written: idsOf(template),
          page: kept,
          chosen: stays ? chosen : (first?.id ?? null),
          canUndo: past.length > 0,
          canRedo: next.length > 0,
          justSaved: isSame || justSaved?.away === true ? justSaved : null,
          // Those of another template say nothing of this one.
          ...(!isSame && { looks: null }),
        });
      } catch (e) {
        if (turn === opening) set({ error: reasonOf(e) });
      }
    },

    choose(id) {
      const button = get().template?.buttons.find((one) => one.id === id);
      if (button === undefined) return;
      joining = undefined;
      set({ ...CARD, chosen: id, refused: null, ...(button.place.kind === "page" && { page: placeKey(button.place) }) });
    },

    showPage(key) {
      set({ page: key });
    },

    change(fn, { join } = {}) {
      const before = now();
      if (before === null) return;
      const template = fn(before.template);
      if (sameTemplate(template, before.template)) return;
      const after = { ...before, template };
      const last = past.at(-1);
      if (join !== undefined && join === joining && last !== undefined) last.after = after;
      else past.push({ before, after });
      next = [];
      joining = join;
      show(after);
    },

    add(place, row, col) {
      const { template, saved } = get();
      if (template === null) return;
      const button = newButton(freshId(template, saved, ...undoable()), place, row, col);
      changeTo({ ...template, buttons: [...template.buttons, button] }, button.id);
      set(CARD);
    },

    async remove(id) {
      const { template } = get();
      const gone = template?.buttons.find((button) => button.id === id);
      if (template === null || gone === undefined) return;
      const without = { ...template, buttons: template.buttons.filter((button) => button !== gone) };
      if (!(await holdsTogether(without))) return;
      const place = placeKey(gone.place);
      const left = inOrder(without).filter((button) => placeKey(button.place) === place);
      const next = left.find(({ row, col }) => row > gone.row || (row === gone.row && col > gone.col)) ?? left.at(-1);
      changeTo(without, next?.id ?? inOrder(without)[0]?.id ?? null);
    },

    showPane(pane) {
      set({ pane, refused: null });
    },

    addPage(folder, { back }) {
      const { template, saved, page: shown } = get();
      const like = template?.pages.find(({ place }) => placeKey(place) === shown) ?? template?.pages[0];
      if (template === null || like === undefined) return;
      const id = freshPlaceId("page", template, saved, ...undoable());
      const place: EditPlace = { kind: "page", folder, page: id };
      const page: EditPage = { place, name: null, nameLanguage: null, rows: like.rows, cols: like.cols, minRows: 0, minCols: 0 };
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
      const result = leaving(template, { page: place });
      if ("why" in result || !(await holdsTogether(result.template))) return;
      const left = result.template;
      const { page: shown, chosen } = get();
      const isLeft = (one: string | undefined) => left.pages.some((page) => placeKey(page.place) === one);
      // The one after it among those of its place, or the one before.
      const folder = place.kind === "page" ? place.folder : null;
      const beside = left.pages.filter((page) => inDeck(page.place, folder)).map((page) => placeKey(page.place));
      const before = template.pages.slice(0, at).filter((page) => inDeck(page.place, folder)).length;
      const page = [shown, beside[before], beside.at(-1), placeKey(left.pages[0].place)].find(isLeft) ?? "";
      const stays = left.buttons.some(({ id }) => id === chosen);
      const first = inOrder(left).find((button) => placeKey(button.place) === page);
      changeTo(left, stays ? chosen : (first?.id ?? null), { page });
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

    copy(action) {
      set({ copied: action });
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
      if (saved === null || editor === null || template === null || sameTemplate(saved, template)) return;
      const stays = saved.buttons.some(({ id }) => id === chosen);
      // The page shown may be a new one.
      const pages = saved.pages.map(({ place }) => placeKey(place));
      const shown = pages.includes(page) ? page : (pages[0] ?? "");
      const first = inOrder(saved).find(({ place }) => placeKey(place) === shown);
      changeTo(saved, stays ? chosen : (first?.id ?? null), { page: shown, base: editor.revision, written: idsOf(saved) });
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
      became = null;
      // What was being read is what there was before.
      opening += 1;
      set({ saving: true, error: null, changedOutside: false });
      // It may be deleted meanwhile: what comes of saving it is of no template there is.
      const isGone = () => get().editor?.key !== editor.key;
      try {
        const done = await send(editor, base, template, asCopy);
        // They said no: it is all as it was.
        if (done === null || isGone()) return;
        const { key, label, revision, notShown, still, left, pictures } = done;
        settle(pictures);
        const { onPanel, template: now, pictures: drawings } = get();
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
        set({
          editor: {
            ...editor,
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
          justSaved: {
            name: nameOfTemplate(label),
            copy: isAnother && !isFolder,
            folder: isFolder ? nameOfTemplate(key) : null,
            notShown,
            still,
            left,
            // The panel may have been asked already what it shows: what was just saved, by its new name.
            away: isElsewhere({ editor, onPanel }) && onPanel?.key !== key,
          },
        });
      } catch (e) {
        if (!isGone()) set({ error: reasonOf(e), changedOutside: (e as Partial<NotSaved>)?.changed === true });
      } finally {
        accepting = null;
        set({ saving: false, askingFolder: null });
        // Nothing was opened in its place while it was being saved.
        if (get().editor === null) void get().open();
      }
      if (get().error !== null) return;
      // Without changes, what is shown is the template on the panel.
      isMine = true;
      await get().open();
    },

    forgetTemplate(key) {
      if (get().editor?.key !== key) return;
      forget();
      isMine = false;
      set({ ...UNTOUCHED, editor: null, saved: null, template: null, base: 0, written: new Set(), chosen: null, page: "", justSaved: null });
      // Whether it can be a folder is not asked any more, and nobody has to say what to do with its changes.
      get().answerFolder(false);
      if (get().asking && !get().saving) void get().answer("discard");
      void get().open();
    },

    leave(then) {
      if (!get().dirty) return then((key) => key);
      after = then;
      set({ asking: true });
    },

    async answer(what) {
      const then = after;
      became = null;
      if (what === "save") {
        await get().save();
        // It says why at the foot, and the question goes: there is something to mend.
        if (get().dirty) {
          after = null;
          set({ asking: false });
          return;
        }
      } else if (what === "discard") {
        get().discard();
      }
      after = null;
      set({ asking: false });
      if (what === "stay") return;
      // Saving, above, may have set it.
      const renamed = became as { from: string | null; to: string } | null;
      then?.((key) => (key === renamed?.from ? renamed.to : key));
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
// They are asked of each draft. One that comes after the answer to a newer one is not shown, and one that
// fails leaves what there was.
useEditorStore.subscribe(({ template, editor }, before) => {
  if (template === before.template) return;
  const turn = ++asked;
  // What was asked of another template is not waited for any more.
  if (editor?.key !== before.editor?.key) answered = turn - 1;
  if (template === null || editor === null) return;
  panelApi
    .lookEdit(editor.key, editor.revision, template)
    .then((looks) => {
      if (turn <= answered) return;
      answered = turn;
      useEditorStore.setState({ looks });
    })
    .catch(() => {});
});

// Closing, quitting and another template ask first while there is something to save.
useEditorStore.subscribe(({ dirty }, before) => {
  if (dirty !== before.dirty) void panelApi.editorUnsaved(dirty).catch(() => {});
});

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
