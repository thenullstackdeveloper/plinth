import { create } from "zustand";

import { type ActionError, buttonName, type Failed } from "../actionError";
import * as panelApi from "../adapters/panelApi";
import type {
  ComponentDto,
  GestureKind,
  NavIntent,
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
  /**
   * Why the last press, change of page or load failed, shown on the error strip until it is
   * tapped or the next one works. What Rust refuses (the lock, the last page, a view that has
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
   * undoes a change of page or of template on its way. A failure keeps the view.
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
   * nothing, and one that is not does nothing; anything else is `press`.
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

export const usePanelStore = create<PanelState>()((set, get) => ({
  view: null,
  images: {},
  error: null,
  templateErrors: [],
  quitPrompt: null,
  question: null,

  // The images first, so the view never names an image the table does not have yet.
  load: async () => {
    const images = await fetchSafeImages();
    try {
      set({ view: await panelApi.renderState(), images, error: null });
    } catch (reason) {
      set({ error: { failed: { what: "load" }, reason: String(reason) } });
    }
  },

  // Only the view: an error a press left stays on screen until the next press or load.
  refresh: async () => {
    try {
      const view = await panelApi.renderState(get().view?.generation);
      const shown = get().view;
      if (shown === null || view.view.key !== shown.view.key || view.generation !== shown.generation) return;
      set({ view });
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
      const images = onlySafe(await panelApi.fetchTemplateImages());
      const turn = ++stillView.asked;
      const view = still(await panelApi.renderState());
      if (isNewer(stillImages, load)) set(isNewer(stillView, turn) ? { view, images } : { images });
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
        const view = await panelApi.press(componentId, viewKey, touch, gesture, confirmed);
        if (view !== null) set({ view, error: null });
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
  // lock has just been let go, Rust would take it.
  pressButton: async (component, viewKey, touch = false, gesture) => {
    if (component.appAction === "quit") {
      if (!component.enabled) return;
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
          const view = await panelApi.releasePress(componentId);
          if (view !== null) set({ view });
        } catch (reason) {
          set({ error: { failed, reason: String(reason) } });
        }
      })(),
    ),

  navigate: (intent) =>
    untilAnswered(
      (async () => {
        try {
          set({ view: await panelApi.navigate(intent), error: null });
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

  dismissError: () => set({ error: null }),
}));
