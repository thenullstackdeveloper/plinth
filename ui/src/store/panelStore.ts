import { create } from "zustand";

import { type ActionError, buttonName, type Failed } from "../actionError";
import * as panelApi from "../adapters/panelApi";
import type {
  ComponentDto,
  GestureKind,
  NavIntent,
  PluginStopped,
  RenderView,
  TemplateError,
  TemplateImages,
  TemplateQuestion,
  ViewKey,
} from "../adapters/panelApi";
import { safeImageSrc } from "../image";

/** The press of a Quit waiting for its answer: what `press` sends if it is confirmed. */
export type QuitPrompt = { componentId: string; viewKey: ViewKey; touch: boolean };

type PanelState = {
  /** The view the backend last returned: the single source of truth. */
  view: RenderView | null;
  /** Image id → `data:` URI of the template on screen, only the URIs `safeImageSrc` lets through. */
  images: TemplateImages;
  /** The drawings of the widgets, each an SVG by its name. */
  looks: Record<string, string>;
  /**
   * Why the last press, change of page or load failed, shown on the error strip until it is
   * tapped or the next one works; or the plugin that stopped, which is told once and stays until
   * it is tapped. What Rust refuses (the lock, the last page, a view that has
   * gone) is no error: it answers with the view.
   */
  error: ActionError | null;
  /**
   * What did not load, a template or `launchers.json`: the first is on the error card, and closing
   * it shows the next.
   */
  templateErrors: TemplateError[];
  /** The Quit the panel is asking about, `null` while it asks nothing. */
  quitPrompt: QuitPrompt | null;
  /** Whether to change the template, as Rust asks it, `null` while it asks nothing. */
  question: TemplateQuestion | null;
  load(): Promise<void>;
  /**
   * Asks for the view again, without the images: a value on screen changed. The view that comes
   * is kept only if it is still of the view on screen, its `key` and `generation`, so it never
   * undoes a change of page or of template on its way. Nor is it kept if a press was answered
   * meanwhile, since it may be of before: then it is asked for again. A failure keeps the view.
   */
  refresh(): Promise<void>;
  /**
   * The view again, in the language Plinth speaks now: `refresh`, once more if a press or a change of
   * page was on its way, since its answer may be in the language of before. An error stays as it came.
   */
  retell(): Promise<void>;
  /**
   * The panel to be looked at and not used, as Plinth settings shows it small: its images and its
   * view, which does not move whatever the user or the template say. If either fails, everything
   * stays as it was, and it is no error.
   */
  loadStill(): Promise<void>;
  /** The view of `loadStill` again, on whatever page it is now, without the images. */
  refreshStill(): Promise<void>;
  /**
   * A press on `componentId`, made on the view of key `viewKey`: whoever
   * presses says which view it saw, whether a finger made it (`touch`), and
   * which `gesture` made it, none for a tap.
   */
  press(componentId: string, viewKey: ViewKey, touch?: boolean, gesture?: GestureKind, confirmed?: boolean): Promise<void>;
  /**
   * A press on `component`: an enabled Quit opens the prompt and sends
   * nothing, and one that is not only asks for the view again, which may be
   * of before; anything else is `press`.
   * Quit only ever has a tap.
   */
  pressButton(component: ComponentDto, viewKey: ViewKey, touch?: boolean, gesture?: GestureKind): Promise<void>;
  /**
   * The pointer that went down on `componentId`, a button that repeats, lifted, left it or was
   * cancelled: Rust stops the repeat. It goes once the down press of that button has its answer.
   * It is the end of that press, not a new one, so it leaves the error the press left.
   */
  releasePress(componentId: string): Promise<void>;
  /** Closes the prompt, then sends its press, the only one marked as confirmed. Does nothing without a prompt. */
  confirmQuit(): Promise<void>;
  /** Closes the prompt and sends nothing. */
  cancelQuit(): void;
  /** Shows what Rust asks, in place of the quit prompt, or takes it away with `null`. */
  showQuestion(question: TemplateQuestion | null): void;
  /** Takes the question away and answers it. What comes of it comes as the panel's own change. */
  answerQuestion(change: boolean): Promise<void>;
  /** A change of view, such as a swipe's next page. */
  navigate(intent: NavIntent): Promise<void>;
  /** Puts what did not load at the start behind any card already shown. */
  queueTemplateErrors(errors: TemplateError[]): void;
  /**
   * Shows what the user has just picked in the tray in place of the card on screen, if any. One
   * waiting for the same file says nothing newer, so it goes.
   */
  showTemplateError(e: TemplateError): void;
  /** Takes the card away, and shows the next one waiting. */
  dismissTemplateError(): void;
  /** Tells on the error strip that a plugin stopped, and why. */
  showPluginStopped(stopped: PluginStopped): void;
  /** Takes the error strip away. */
  dismissError(): void;
};

/**
 * The template's images that pass `safeImageSrc`. If the backend cannot send
 * them, the panel still loads, without images.
 */
async function fetchSafeImages(): Promise<TemplateImages> {
  try {
    return onlySafe(await panelApi.fetchTemplateImages());
  } catch {
    // No images: the buttons show their labels.
    return {};
  }
}

/** Those of the images `sent` that pass `safeImageSrc`. */
function onlySafe(sent: unknown): TemplateImages {
  const images: TemplateImages = {};
  if (typeof sent !== "object" || sent === null) return images;
  for (const [id, uri] of Object.entries(sent)) {
    const safe = safeImageSrc(uri);
    if (safe !== null) images[id] = safe;
  }
  return images;
}

/** The drawings of the widgets. Without them the panel still loads: its widgets show only their texts. */
async function fetchLooks(): Promise<Record<string, string>> {
  try {
    const sent: unknown = await panelApi.fetchWidgetLooks();
    if (typeof sent !== "object" || sent === null) return {};
    return Object.fromEntries(Object.entries(sent).filter((each): each is [string, string] => typeof each[1] === "string"));
  } catch {
    return {};
  }
}

/** `view` with nothing that moves: neither its pictures nor the change that brought it. */
function still(view: RenderView): RenderView {
  return { ...view, motion: "reduced", transition: "none" };
}

/**
 * The turns of what is asked for the still panel, its images and its view: `asked` counts them, and
 * `shown` is the last one shown. An answer older than that is not shown; one still on its way never
 * holds back those before it, since it may fail.
 */
const stillImages = { asked: 0, shown: 0 };
const stillView = { asked: 0, shown: 0 };

/** Whether the answer of `turn` is newer than what is shown; if so, it is what is shown from now on. */
function isNewer(turns: { shown: number }, turn: number): boolean {
  if (turn < turns.shown) return false;
  turns.shown = turn;
  return true;
}

/**
 * The turns of what brings the view of the panel. Rust does each thing apart, so an answer may come after that of
 * something newer, or say what there was before it. `commands` are what may change the panel, the presses, their
 * releases and the changes of page, and `refreshes` only read it. `answers` counts those of the commands that were
 * shown; `waiting`, all that has no answer yet, and `running` the commands among them. With a command and anything
 * else at once, `isMixed`, nobody knows which was done last: the view is asked for once more when all are answered.
 */
const turns = {
  commands: { asked: 0, shown: 0 },
  refreshes: { asked: 0, shown: 0 },
  answers: 0,
  waiting: 0,
  running: 0,
  isMixed: false,
  /**
   * The images, whose ids start again with each template, and the drawings of the widgets: they come with the view of a load and are shown with it
   * or not at all. `isLacking` while those of the last load were left out: the view then comes with them again.
   */
  images: { asked: 0, shown: 0, isLacking: false },
};

/** The images and the drawings a load asked for, and its turn. */
type Loaded = { images: TemplateImages; looks: Record<string, string>; turn: number };

/** What was asked of Rust and has no answer yet, that brings a view: the presses, their releases and the changes of page. */
const asked = new Set<Promise<void>>();

/** Keeps `request` among those with no answer until it has one. */
async function untilAnswered(request: Promise<void>): Promise<void> {
  asked.add(request);
  await request;
  asked.delete(request);
}

/** The down press of each button that repeats, while Rust has not answered it: what its release waits for. */
const downs = new Map<string, Promise<void>>();

export const usePanelStore = create<PanelState>()((set, get) => {
  /** Asks for something that brings a view, and once all is answered, for the view again if there is any doubt. */
  const inTurn = async <T>(isCommand: boolean, ask: () => Promise<T>): Promise<T> => {
    if (turns.waiting > 0 && (isCommand || turns.running > 0)) turns.isMixed = true;
    turns.waiting += 1;
    if (isCommand) turns.running += 1;
    try {
      return await ask();
    } finally {
      turns.waiting -= 1;
      if (isCommand) turns.running -= 1;
      if (turns.waiting === 0 && turns.isMixed) {
        turns.isMixed = false;
        void settle();
      }
    }
  };
  /**
   * What is put of the images `loaded` before a view `since` generations newer than the one shown: none if they are
   * of an older template, or of a load before the one whose images are shown.
   */
  const imagesOf = (loaded: Loaded | null, since: number): Partial<PanelState> => {
    if (loaded === null) return {};
    if (since < 0) {
      if (loaded.turn >= turns.images.shown) turns.images.isLacking = true;
      return {};
    }
    if (!isNewer(turns.images, loaded.turn)) return {};
    turns.images.isLacking = false;
    return { images: loaded.images, looks: loaded.looks };
  };
  /**
   * The view of a command: `ask` gives it, or null for none. It is shown unless a newer one is, with the images
   * that were `loaded` for it (`imagesOf`), and what `moreOf` says then is put either way.
   */
  const command = async (ask: () => Promise<RenderView | null>, moreOf: () => Partial<PanelState> = () => ({}), loaded: Loaded | null = null): Promise<void> => {
    const turn = ++turns.commands.asked;
    await inTurn(true, async () => {
      const view = await ask();
      if (view === null) return;
      // Of another template, whichever was loaded last is the newer.
      const since = view.generation - (get().view?.generation ?? view.generation);
      const images = imagesOf(loaded, since);
      const more = moreOf();
      if (since < 0 || (!isNewer(turns.commands, turn) && since === 0)) return set({ ...more, ...images });
      turns.answers += 1;
      set({ view, ...more, ...images });
    });
  };
  /** The images and the drawings, with their turn. */
  const loadImages = async (): Promise<Loaded> => {
    const turn = ++turns.images.asked;
    const [images, looks] = await Promise.all([fetchSafeImages(), fetchLooks()]);
    return { images, looks, turn };
  };
  /** The view once more, whatever its page, and its images if they are lacking: with nothing else on its way it is what there is. */
  const settle = async (): Promise<void> => {
    try {
      const loaded = turns.images.isLacking ? await loadImages() : null;
      await reread((view) => view.generation === get().view?.generation, loaded);
    } catch {
      // It was a doubt, and what is shown came from Rust.
    }
  };
  /** Asks for the view, and shows it if it `isOfThis` panel still and nothing newer is shown. */
  const reread = async (isOfThis: (view: RenderView) => boolean, loaded: Loaded | null = null): Promise<void> => {
    const [turn, answers] = [++turns.refreshes.asked, turns.answers];
    await inTurn(false, async () => {
      const view = await panelApi.renderState(get().view?.generation);
      if (answers === turns.answers && isOfThis(view) && isNewer(turns.refreshes, turn)) set({ view, ...imagesOf(loaded, 0) });
    });
  };

  /** What works takes away the error of what did not, but not that a plugin stopped: nobody says it again. */
  const noError = (): Partial<PanelState> => (get().error?.failed.what === "plugin" ? {} : { error: null });

  return {
    view: null,
    images: {},
    looks: {},
    error: null,
    templateErrors: [],
    quitPrompt: null,
    question: null,

    // The images first, so the view never names an image the table does not have yet.
    load: async () => {
      const loaded = await loadImages();
      try {
        await command(() => panelApi.renderState(), noError, loaded);
      } catch (reason) {
        set({ error: { failed: { what: "load" }, reason: String(reason) } });
      }
    },

    // Only the view: an error a press left stays on screen until the next press or load.
    refresh: async () => {
      try {
        await reread((view) => {
          const shown = get().view;
          return shown !== null && view.view.key === shown.view.key && view.generation === shown.generation;
        });
      } catch (reason) {
        set({ error: { failed: { what: "load" }, reason: String(reason) } });
      }
    },

    retell: async () => {
      const before = [...asked];
      await get().refresh();
      if (before.length === 0) return;
      await Promise.all(before);
      await get().refresh();
    },

    // The images and the view each have their turn: a reading that comes in the middle brings a
    // newer view, and the images are still the ones it needs.
    loadStill: async () => {
      const load = ++stillImages.asked;
      try {
        const [sent, looks] = await Promise.all([panelApi.fetchTemplateImages(), fetchLooks()]);
        const images = onlySafe(sent);
        const turn = ++stillView.asked;
        const view = still(await panelApi.renderState());
        if (isNewer(stillImages, load)) set(isNewer(stillView, turn) ? { view, images, looks } : { images, looks });
      } catch {
        // What was shown stays.
      }
    },

    refreshStill: async () => {
      const turn = ++stillView.asked;
      try {
        const view = still(await panelApi.renderState());
        if (isNewer(stillView, turn)) set({ view });
      } catch {
        // What was shown stays.
      }
    },

    // Both keep Rust's answer as it is: the view, and how it came, are Rust's to say. A dropped
    // press answers `null` and changes nothing, neither the view nor the error. The error names the
    // button as it was when pressed.
    press: async (componentId, viewKey, touch = false, gesture, confirmed) => {
      const failed: Failed = { what: "press", button: buttonName(get().view, componentId) };
      const sent = (async () => {
        try {
          await command(() => panelApi.press(componentId, viewKey, touch, gesture, confirmed), noError);
        } catch (reason) {
          set({ error: { failed, reason: String(reason) } });
        }
      })();
      if (gesture !== "down") return untilAnswered(sent);
      downs.set(componentId, sent);
      await untilAnswered(sent);
      if (downs.get(componentId) === sent) downs.delete(componentId);
    },

    // A Quit never goes to Rust from here. One with `enabled: false` is only what was drawn last: if the
    // lock has just been let go, Rust would take it; and what is drawn may be old, so it is read again.
    pressButton: async (component, viewKey, touch = false, gesture) => {
      if (component.appAction === "quit") {
        if (!component.enabled) return get().refresh();
        set({ quitPrompt: { componentId: component.id, viewKey, touch } });
        return;
      }
      await get().press(component.id, viewKey, touch, gesture);
    },

    // The prompt closes before the press goes out, so it never outlives its answer.
    confirmQuit: async () => {
      const prompt = get().quitPrompt;
      if (prompt === null) return;
      set({ quitPrompt: null });
      await get().press(prompt.componentId, prompt.viewKey, prompt.touch, undefined, true);
    },

    cancelQuit: () => set({ quitPrompt: null }),

    showQuestion(question) {
      set(question === null ? { question } : { question, quitPrompt: null });
    },

    async answerQuestion(change) {
      const { question } = get();
      if (question === null) return;
      set({ question: null });
      try {
        await panelApi.answerTemplateQuestion(question.id, change);
      } catch {
        // The template stays, which is what the panel shows.
      }
    },

    // A release waits for the down press of the same button that may still be on its way, so
    // Rust never sees it first and leaves the repeat running.
    releasePress: (componentId) =>
      untilAnswered(
        (async () => {
          const failed: Failed = { what: "press", button: buttonName(get().view, componentId) };
          await downs.get(componentId);
          try {
            await command(() => panelApi.releasePress(componentId));
          } catch (reason) {
            set({ error: { failed, reason: String(reason) } });
          }
        })(),
      ),

    navigate: (intent) =>
      untilAnswered(
        (async () => {
          try {
            await command(() => panelApi.navigate(intent), noError);
          } catch (reason) {
            set({ error: { failed: { what: "page" }, reason: String(reason) } });
          }
        })(),
      ),

    // Only the card changes: the view stays the one of the template on screen.
    queueTemplateErrors: (errors) => set((s) => ({ templateErrors: [...s.templateErrors, ...errors] })),

    showTemplateError: (e) =>
      set((s) => ({ templateErrors: [e, ...s.templateErrors.slice(1).filter((waiting) => waiting.name !== e.name)] })),

    dismissTemplateError: () => set((s) => ({ templateErrors: s.templateErrors.slice(1) })),

    showPluginStopped: ({ name, reason }) => set({ error: { failed: { what: "plugin", name }, reason } }),

    dismissError: () => set({ error: null }),
  };
});
