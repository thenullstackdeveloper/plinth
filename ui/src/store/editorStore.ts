import { create } from "zustand";

import * as panelApi from "../adapters/panelApi";
import {
  type EditButton,
  type EditFolder,
  type EditPlace,
  type Editor,
  type EditProblem,
  type EditTemplate,
  type NotSaved,
  type Reason,
  reasonOf,
  type Saved,
  type TemplateChoice,
} from "../adapters/panelApi";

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

/** `button_1`, or the first one after it that is in neither of the templates: one taken away keeps its name until it is saved. */
export function freshId(template: EditTemplate, saved: EditTemplate | null): string {
  const taken = new Set([...template.buttons, ...(saved?.buttons ?? [])].map(({ id }) => id));
  let n = 1;
  while (taken.has(`button_${n}`)) n += 1;
  return `button_${n}`;
}

/** What a page or a folder is left without, as Rust says it: a change that does it is not made. */
const CUT_OFF = ["no-way-in", "no-way-out", "empty-page"];

/** `template` with what its new buttons lack, so that nothing else wrong with it is hidden. */
function finished(template: EditTemplate): EditTemplate {
  const buttons = template.buttons.map((button) => ({
    ...button,
    label: button.label.trim() === "" ? button.id : button.label,
    tap: button.tap ?? (button.shows ? null : { kind: "keys" as const, keys: ["a"] }),
  }));
  return { ...template, buttons };
}

const same = (a: EditTemplate, b: EditTemplate) => a === b || JSON.stringify(a) === JSON.stringify(b);

/** How long after the last change the draft is checked. */
const CHECK_MS = 150;

/** A draft, and what was shown of it. */
type Moment = { template: EditTemplate; chosen: string | null; page: string };

/** A change: what there was before it and after it, each with the button it was made on. */
type Step = { before: Moment; after: Moment };

/** What was saved a moment ago: `away`, when the panel shows another template, and `copy`, in one of its own. */
type JustSaved = Pick<Saved, "notShown" | "still"> & { name: string; copy: boolean; away: boolean };

type EditorState = {
  /** What was opened: everything but the draft. */
  editor: Editor | null;
  /** The template as it is saved. */
  saved: EditTemplate | null;
  /** The draft. */
  template: EditTemplate | null;
  /** The button chosen, by its id. */
  chosen: string | null;
  /** The page shown, by its `placeKey`. */
  page: string;
  /** Whether the draft has something to save. */
  dirty: boolean;
  /** What is wrong with the draft, as Rust said last. */
  problem: EditProblem | null;
  /** Why the last thing asked was not done, until the next one. */
  refused: Reason | null;
  canUndo: boolean;
  canRedo: boolean;
  /** The template on the panel now. */
  onPanel: TemplateChoice | null;
  /** Whether what to do with the changes is being asked. */
  asking: boolean;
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
  /** Gives a page that many rows and columns. */
  resize(place: EditPlace, rows: number, cols: number): void;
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
  /** Whether what is opened next is what was just saved here, whose changes can still be undone. */
  let isMine = false;

  const forget = () => {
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
      const { editor, template } = get();
      if (editor === null || template === null) return;
      try {
        const problem = await panelApi.checkEdit(editor.key, editor.revision, template);
        if (turn === checking) set({ problem });
      } catch {
        // Saving checks it again, and says why.
      }
    }, CHECK_MS);
  };

  /** Shows `moment` as the draft. */
  const show = (moment: Moment) => {
    const { saved, changedOutside, error } = get();
    const dirty = saved !== null && !same(moment.template, saved);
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
    const { template, chosen, page } = get();
    return template === null ? null : { template, chosen, page };
  };
  /** Makes `template` the draft, with `chosen` as its button: a step to undo. */
  const changeTo = (template: EditTemplate, chosen: string | null) => {
    const before = now();
    if (before === null) return;
    const after = { ...before, template, chosen };
    past.push({ before, after });
    next = [];
    joining = undefined;
    show(after);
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
    chosen: null,
    page: "",
    onPanel: null,
    asking: false,
    justSaved: null,
    saving: false,
    ...UNTOUCHED,

    async open() {
      const turn = ++opening;
      void readPanel();
      const isLate = () => turn !== opening || get().dirty || get().saving;
      // What the panel shows now may change what is wrong with the draft: its size, or its lock.
      if (get().dirty) checkSoon();
      if (isLate()) return;
      try {
        const editor = await panelApi.openEditor();
        // It was changed while it was being read.
        if (isLate()) return;
        const { template } = editor;
        const { chosen, page, justSaved, editor: before, saved } = get();
        const isSame = before !== null && before.key === editor.key;
        const isAsItWas = isSame && saved !== null && same(saved, template);
        // What was done can still be undone, if it is what it was done to.
        if (!isAsItWas && !(isSame && isMine)) forget();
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
          page: kept,
          chosen: stays ? chosen : (first?.id ?? null),
          canUndo: past.length > 0,
          canRedo: next.length > 0,
          justSaved: isSame || justSaved?.away === true ? justSaved : null,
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
      if (same(template, before.template)) return;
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
      const button: EditButton = {
        id: freshId(template, saved),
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
        hasLook: false,
        keysLanguage: null,
        changesEveryLanguage: false,
        onPanel: { kind: "shown" },
        icon: null,
      };
      changeTo({ ...template, buttons: [...template.buttons, button] }, button.id);
    },

    async remove(id) {
      const { editor, template } = get();
      const gone = template?.buttons.find((button) => button.id === id);
      if (editor === null || template === null || gone === undefined) return;
      const without = { ...template, buttons: template.buttons.filter((button) => button !== gone) };
      try {
        const problem = await panelApi.checkEdit(editor.key, editor.revision, finished(without));
        // It was changed while it was being asked.
        if (get().template !== template) return;
        if (problem !== null && CUT_OFF.includes(problem.reason)) return set({ refused: problem });
      } catch (e) {
        return set({ refused: reasonOf(e) });
      }
      const place = placeKey(gone.place);
      const left = inOrder(without).filter((button) => placeKey(button.place) === place);
      const next = left.find(({ row, col }) => row > gone.row || (row === gone.row && col > gone.col)) ?? left.at(-1);
      changeTo(without, next?.id ?? inOrder(without)[0]?.id ?? null);
    },

    resize(place, rows, cols) {
      const key = placeKey(place);
      get().change((template) => ({
        ...template,
        pages: template.pages.map((page) => (placeKey(page.place) === key ? { ...page, rows, cols } : page)),
      }));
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
      const { saved } = get();
      if (saved === null) return;
      get().change(() => saved);
      joining = undefined;
      const { template, chosen, page } = get();
      if (template === null || template.buttons.some(({ id }) => id === chosen)) return;
      const first = inOrder(template).find(({ place }) => placeKey(place) === page);
      set({ chosen: first?.id ?? null });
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
      const { editor, template, saving, problem } = get();
      if (editor === null || template === null || saving || problem !== null) return;
      joining = undefined;
      // What was being read is what there was before.
      opening += 1;
      set({ saving: true, error: null, changedOutside: false });
      try {
        const { key, label, revision, notShown, still } = await panelApi.saveEdit(
          editor.key,
          editor.revision,
          template,
          asCopy,
        );
        const { onPanel, template: draft } = get();
        const copy = key !== editor.key;
        set({
          editor: { ...editor, key, label, revision, own: true, copyName: null },
          saved: template,
          dirty: draft !== null && !same(draft, template),
          justSaved: {
            name: nameOfTemplate(label),
            copy,
            notShown,
            still,
            away: isElsewhere({ editor, onPanel }),
          },
        });
      } catch (e) {
        set({ error: reasonOf(e), changedOutside: (e as Partial<NotSaved>)?.changed === true });
      } finally {
        set({ saving: false });
      }
      if (get().error !== null) return;
      // Without changes, what is shown is the template on the panel.
      isMine = true;
      await get().open();
    },

    leave(then) {
      if (!get().dirty) return then();
      after = then;
      set({ asking: true });
    },

    async answer(what) {
      const then = after;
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
      if (what !== "stay") then?.();
    },
  };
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
