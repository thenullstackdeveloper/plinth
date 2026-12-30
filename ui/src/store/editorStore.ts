import { create } from "zustand";

import * as panelApi from "../adapters/panelApi";
import {
  type EditButton,
  type EditFolder,
  type EditPlace,
  type Editor,
  type EditTemplate,
  type NotSaved,
  type Reason,
  reasonOf,
  type Saved,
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

const same = (a: EditTemplate, b: EditTemplate) => a === b || JSON.stringify(a) === JSON.stringify(b);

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
  /** What was saved a moment ago, while nothing else has been done: `copy`, in a template of its own. */
  justSaved: (Pick<Saved, "notShown" | "still"> & { copy: boolean }) | null;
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
  /** Changes the draft: `fn` gives the new one. */
  change(fn: (template: EditTemplate) => EditTemplate): void;
  /** Saves the draft; with `asCopy`, in a template of its own. */
  save(asCopy?: boolean): Promise<void>;
  /** Drops the draft and opens the template as its file is now. */
  readAgain(): Promise<void>;
};

/** Whether the draft has something to save. */
export const isDirty = ({ template, saved }: Pick<EditorState, "template" | "saved">): boolean =>
  template !== null && saved !== null && !same(template, saved);

export const useEditorStore = create<EditorState>()((set, get) => {
  /** The last time it was opened: an older answer that comes later is not shown. */
  let opening = 0;
  return {
    editor: null,
    saved: null,
    template: null,
    chosen: null,
    page: "",
    justSaved: null,
    changedOutside: false,
    saving: false,
    error: null,

    async open() {
      const turn = ++opening;
      const isLate = () => turn !== opening || isDirty(get()) || get().saving;
      if (isLate()) return;
      try {
        const editor = await panelApi.openEditor();
        // It was changed while it was being read.
        if (isLate()) return;
        const { template } = editor;
        set(({ chosen, page, justSaved, editor: before }) => {
          const isSame = before !== null && before.key === editor.key;
          const pages = pageTabs(template);
          const kept = isSame && pages.some(({ key }) => key === page) ? page : (pages[0]?.key ?? "");
          const stays = isSame && template.buttons.some(({ id }) => id === chosen);
          const first = inOrder(template).find(({ place }) => placeKey(place) === kept);
          return {
            editor,
            saved: template,
            template,
            page: kept,
            chosen: stays ? chosen : (first?.id ?? null),
            justSaved: isSame ? justSaved : null,
            changedOutside: false,
            error: null,
          };
        });
      } catch (e) {
        if (turn === opening) set({ error: reasonOf(e) });
      }
    },

    choose(id) {
      const button = get().template?.buttons.find((one) => one.id === id);
      if (button === undefined) return;
      set({ chosen: id, ...(button.place.kind === "page" && { page: placeKey(button.place) }) });
    },

    showPage(key) {
      set({ page: key });
    },

    change(fn) {
      const { template } = get();
      if (template === null) return;
      // A file that is another one now is still so: it is answered, whatever is changed.
      set(({ error, changedOutside }) => ({
        template: fn(template),
        justSaved: null,
        error: changedOutside ? error : null,
      }));
    },

    async readAgain() {
      const { saved } = get();
      set({ template: saved });
      await get().open();
    },

    async save(asCopy = false) {
      const { editor, template, saving } = get();
      if (editor === null || template === null || saving) return;
      // What was being read is what there was before.
      opening += 1;
      set({ saving: true, error: null, changedOutside: false });
      try {
        const { key, label, revision, ...rest } = await panelApi.saveEdit(editor.key, editor.revision, template, asCopy);
        set({
          editor: { ...editor, key, label, revision, own: true, copyName: null },
          saved: template,
          justSaved: { ...rest, copy: key !== editor.key },
        });
      } catch (e) {
        set({ error: reasonOf(e), changedOutside: (e as Partial<NotSaved>)?.changed === true });
      } finally {
        set({ saving: false });
      }
    },
  };
});

/** `template` with `fn` done to the button `id`. */
export function changeButton(
  template: EditTemplate,
  id: string,
  fn: (button: EditButton) => EditButton,
): EditTemplate {
  return { ...template, buttons: template.buttons.map((button) => (button.id === id ? fn(button) : button)) };
}
