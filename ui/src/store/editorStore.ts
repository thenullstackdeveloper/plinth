import { create } from "zustand";

import * as panelApi from "../adapters/panelApi";
import {
  type EditAction,
  type EditButton,
  type EditFolder,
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
import { isPanelToggle } from "../buttonStates";
import { NO_LOOK, settled } from "../look";

/** A place as a text, to compare it. */
export function placeKey(place: EditPlace): string {
  return place.kind === "sidebar" ? "sidebar" : `${place.folder ?? ""}/${place.page}`;
}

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

/**
 * `template` with what its new buttons lack and without what may be wrong with the macros that are not as in
 * `saved`, so that a folder cut off is not hidden behind them.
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
      faces: button.faces.map((face) => ({ ...face, tap: whereItGoes(face.tap) })),
    };
  });
  return { ...template, buttons };
}

const same = <T>(a: T, b: T) => a === b || JSON.stringify(a) === JSON.stringify(b);

/**
 * Whether two templates are the same. What a button is a copy of is no change: once saved, it is one like the others.
 * Nor is the language of a name that a state does not have any more.
 */
function sameTemplate(a: EditTemplate, b: EditTemplate): boolean {
  const bare = (template: EditTemplate) => ({
    ...template,
    buttons: template.buttons.map((button) => ({
      ...button,
      copyOf: null,
      faces: button.faces.map((face) => (face.label === null ? { ...face, labelLanguage: null } : face)),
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
  written: ReadonlySet<string>;
  chosen: string | null;
  page: string;
};

const idsOf = ({ buttons }: EditTemplate): ReadonlySet<string> => new Set(buttons.map(({ id }) => id));

/** A change: what there was before it and after it, each with the button it was made on. */
type Step = { before: Moment; after: Moment };

/**
 * What was saved a moment ago: `away`, when the panel shows another template; `copy`, in one of its own; and
 * `folder`, when it was a file alone and is a folder now.
 */
type JustSaved = Pick<Saved, "notShown" | "still"> &
  Partial<Pick<Saved, "left">> & { name: string; copy: boolean; folder?: boolean; away: boolean };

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
  /** The draft `looks` is of: with another one, what is changed may look otherwise. */
  looksOf: EditTemplate | null;
  /** Whether the last time it was asked how they look it could not be said: `looks` is what there was before. */
  looksFailed: boolean;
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
  /** Does `then`, which would lose the changes: with any, what to do with them is asked first. */
  leave(then: () => void): void;
  /** The answer to what `leave` asked. */
  answer(what: "save" | "discard" | "stay"): Promise<void>;
  /** The answer to whether the template can be the folder `askingFolder`. */
  answerFolder(yes: boolean): void;
};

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
  let after: (() => void) | null = null;
  /** What waits for whether the template can be a folder. */
  let accepting: ((yes: boolean) => void) | null = null;
  /** Whether what is opened next is what was just saved here, whose changes can still be undone. */
  let isMine = false;
  /** Each text the draft can be made of, by its number, as it was opened. */
  const texts = new Map<number, EditTemplate>();

  const forget = () => {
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
    const dirty = saved !== null && !sameTemplate(moment.template, saved);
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
    if ("why" in result) return set({ refused: result, chosen: id, ...pageOf(button) });
    if (sameTemplate(result.template, template)) return;
    if (await holdsTogether(result.template)) {
      const now = result.template.buttons.find((one) => one.id === id) ?? button;
      changeTo(result.template, id, pageOf(now));
    } else if (get().template === template) {
      set({ chosen: id, ...pageOf(button) });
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
      const { active } = await panelApi.listTemplates();
      set({ onPanel: active });
    } catch {
      // Without an answer nothing is said of it.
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
    onPanel: null,
    asking: false,
    askingFolder: null,
    justSaved: null,
    saving: false,
    copied: null,
    pictures: {},
    looks: null,
    looksOf: null,
    looksFailed: false,
    ...UNTOUCHED,

    async open() {
      const turn = ++opening;
      void readPanel();
      const isLate = () => turn !== opening || get().dirty || get().saving;
      // What the panel shows now may change what is wrong with the draft: its size, or its lock.
      if (get().dirty) checkSoon();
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
        isMine = false;
        texts.set(editor.revision, template);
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
      set({ chosen: id, refused: null, ...(button.place.kind === "page" && { page: placeKey(button.place) }) });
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
      const button: EditButton = {
        id: freshId(template, saved, ...past.map(({ before }) => before.template)),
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
      changeTo({ ...template, buttons: [...template.buttons, button] }, button.id);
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
      const chosen = next ?? inOrder(without)[0];
      changeTo(without, chosen?.id ?? null, chosen && pageOf(chosen));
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
      if ("why" in result) set({ refused: result, chosen: id, ...pageOf(button) });
      else if (sameTemplate(result.template, template)) get().choose(id);
      else changeTo(result.template, id, pageOf(button));
    },

    duplicate(id) {
      const { editor, template, saved, written } = get();
      const button = template?.buttons.find((one) => one.id === id);
      if (editor === null || template === null || button === undefined) return;
      const newId = freshId(template, saved, ...past.map(({ before }) => before.template));
      const result = duplicated(template, id, newId, editor.maxSidebar);
      if ("why" in result) return set({ refused: result, chosen: id, ...pageOf(button) });
      // It is written from the text the draft is made of: with neither of the two there, it is a new one.
      const copyOf = [id, button.copyOf].find((one) => one !== null && written.has(one)) ?? null;
      changeTo(changeButton(result.template, newId, (copy) => ({ ...copy, copyOf })), newId, pageOf(button));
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
      if (saved === null || editor === null || template === null || sameTemplate(saved, template)) return;
      const stays = saved.buttons.some(({ id }) => id === chosen);
      const first = inOrder(saved).find(({ place }) => placeKey(place) === page);
      changeTo(saved, stays ? chosen : (first?.id ?? null), { base: editor.revision, written: idsOf(saved) });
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
      try {
        const done = await send(editor, base, template, asCopy);
        // They said no: it is all as it was.
        if (done === null) return;
        const { key, label, revision, notShown, still, left, pictures } = done;
        settle(pictures);
        const { onPanel, template: now, pictures: drawings } = get();
        const saved = settled(template, pictures);
        const draft = now && settled(now, pictures);
        const files = Object.entries(pictures).flatMap(([id, path]) => {
          const drawing = drawings[`new:${id}`];
          return drawing === undefined ? [] : [[path, drawing] as const];
        });
        const isAnother = key !== editor.key;
        const folder = isAnother && editor.own && !asCopy;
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
            copy: isAnother && !folder,
            folder,
            notShown,
            still,
            left,
            // The panel may have been asked already what it shows: what was just saved, by its new name.
            away: isElsewhere({ editor, onPanel }) && onPanel?.key !== key,
          },
        });
      } catch (e) {
        set({ error: reasonOf(e), changedOutside: (e as Partial<NotSaved>)?.changed === true });
      } finally {
        accepting = null;
        set({ saving: false, askingFolder: null });
      }
      if (get().error !== null) return;
      // Leaving was asked meanwhile, and there may be nothing left to ask.
      if (!get().dirty) set({ asking: false });
      // Without changes, what is shown is the template on the panel.
      isMine = true;
      await get().open();
      if (get().dirty) return set({ asking: after !== null });
      const then = after;
      after = null;
      then?.();
    },

    leave(then) {
      if (!get().dirty) return then();
      after = then;
      set({ asking: true });
    },

    async answer(what) {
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
      const then = after;
      after = null;
      set({ asking: false });
      if (what !== "stay") then?.();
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
// They are asked of each draft. One that comes after the answer to a newer one is not shown, and one that
// fails leaves what there was, and it is said.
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
      useEditorStore.setState({ looks, looksOf: template, looksFailed: failed > turn });
    })
    .catch(() => {
      if (turn <= answered) return;
      failed = Math.max(failed, turn);
      useEditorStore.setState({ looksFailed: true });
    });
});

// Closing, quitting and another template ask first while there is something to save.
useEditorStore.subscribe(({ dirty }, before) => {
  if (dirty !== before.dirty) void panelApi.editorUnsaved(dirty).catch(() => {});
});

/** Whether how `button` looks is of before the last change, and what it looks like now is still to come. */
export function isLookPending({ looksOf, looksFailed, template }: Pick<EditorState, "looksOf" | "looksFailed" | "template">, button: EditButton): boolean {
  if (looksOf === null || looksFailed || looksOf === template) return false;
  const colours = ({ tap, look, shows, faces }: EditButton) => [tap, look, shows, faces];
  const before = looksOf.buttons.find(({ id }) => id === button.id);
  return before === undefined || !same(colours(before), colours(button));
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
