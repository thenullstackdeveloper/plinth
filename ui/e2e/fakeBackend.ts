import type { Page } from "@playwright/test";

import type {
  ComponentDto,
  Display,
  DisplaySettings,
  Effects,
  KeyGrid,
  KeySize,
  LayoutMode,
  NavIntent,
  NavTransition,
  PageDto,
  TemplateError,
  TemplateImages,
  ThemeVars,
} from "../src/adapters/panelApi";
import defaultTheme from "../src/testing/fixtures/default-theme.json" with { type: "json" };

/** A game button in the cell `row`, `col`. */
export function game(id: string, label: string, row: number, col: number): ComponentDto {
  return { id, row, col, label, actionKind: "game", appAction: null, enabled: true };
}

/** `component` over `rowSpan` rows and `colSpan` columns from its cell, sent only when more than 1, as Rust does. */
export function spanning(component: ComponentDto, rowSpan: number, colSpan: number): ComponentDto {
  return { ...component, ...(rowSpan > 1 && { rowSpan }), ...(colSpan > 1 && { colSpan }) };
}

/** An app button (a sidebar one) in `row` of its column. */
export function app(id: string, label: string, appAction: string, row: number): ComponentDto {
  return { id, row, col: 0, label, actionKind: "app", appAction, enabled: true };
}

/**
 * Three pages of two buttons side by side: a copy, by hand, of the pages of
 * `crates/plinth-tauri/tests/fixtures/view-contract.yaml`, the template of the contract.
 */
const DEFAULT_PAGES: ComponentDto[][] = [
  [game("world_map", "World map", 0, 0), game("character", "Character", 0, 1)],
  [game("bags", "Bags", 0, 0), game("spellbook", "Spellbook", 0, 1)],
  [game("quest_log", "Quest log", 0, 0), game("talents", "Talents", 0, 1)],
];

/** The ids of `DEFAULT_PAGES`, as `crates/plinth-tauri/tests/fixtures/view-contract.yaml` declares them. */
const DEFAULT_PAGE_IDS: string[] = ["world", "gear", "progress"];

/** The sidebar of `crates/plinth-tauri/tests/fixtures/view-contract.yaml`, copied by hand. */
const SIDEBAR: ComponentDto[] = [
  app("lock", "Lock", "toggle_lock", 0),
  app("switch_side", "Switch side", "switch_sidebar", 1),
  app("quit", "Quit", "quit", 2),
];

/**
 * A page with its grid size, as Rust computes it: the largest `row + rowSpan`
 * and `col + colSpan`, and its `backgroundId` only when it has one.
 */
function withGrid(components: ComponentDto[], backgroundId?: string): PageDto {
  const end = (pick: (c: ComponentDto) => number) => Math.max(0, ...components.map(pick));
  const grid = {
    components,
    rows: end((c) => c.row + (c.rowSpan ?? 1)),
    cols: end((c) => c.col + (c.colSpan ?? 1)),
  };
  return backgroundId === undefined ? grid : { ...grid, backgroundId };
}

export type FakeOptions = {
  sidebarSide?: "left" | "right";
  /** The pages the backend sends, one list of components per page; three pages of two when absent. */
  pages?: ComponentDto[][];
  /**
   * The id of each page, by index, which the view key carries (`root/<id>`). When absent, `world`,
   * `gear` and `progress` for the default pages, and `p0`, `p1`… for the spec's own `pages`.
   */
  pageIds?: string[];
  /** The sidebar buttons, in the order the backend sends them; Lock, Switch side and Quit when absent. */
  sidebar?: ComponentDto[];
  /** The resolved theme the backend sends; the default theme when absent. */
  theme?: ThemeVars;
  /** A component whose press the backend refuses with this error text. */
  failPress?: { componentId: string; error: string };
  /** What `template_images` answers: image id → `data:` URI. None when absent. */
  images?: TemplateImages;
  /** The `backgroundId` of each page, by index, already resolved as Rust does; no background when absent. */
  backgrounds?: (string | undefined)[];
  /** The template's effects; each one absent is its default, `slide` and `lighten`, as Rust resolves it. */
  effects?: Partial<Effects>;
  /** What `list_displays` answers; DISPLAY1, the primary, and DISPLAY2 when absent. */
  displays?: Display[];
  /** The square keys of the page area; `Medium` keys in the 900×300 window, 8×3 of 80px, filling the page area, when absent. */
  grid?: KeyGrid;
};

/** What Rust sends for `Medium` keys, 80px, in the 900×300 window, with `Fill screen`. */
export const DEFAULT_GRID: KeyGrid = { cols: 8, rows: 3, keySize: 80, mode: "fill" };

/** Two displays, as `list_displays` names them on Windows. */
const DEFAULT_DISPLAYS: Display[] = [
  { id: "\\\\.\\DISPLAY1", label: "DISPLAY1 · 1920×1080 (primary)", primary: true },
  { id: "\\\\.\\DISPLAY2", label: "DISPLAY2 · 2560×1440", primary: false },
];

/** What the backend holds of its template, and changes on `emitPanelChanged`. */
type TemplateData = {
  pages: PageDto[];
  /** The id of each page, by index. */
  pageIds: string[];
  sidebar: ComponentDto[];
  theme: ThemeVars;
  images: TemplateImages;
  effects: Effects;
};

/** `options` as the page gets them, with the defaults filled in and the grids computed. */
function templateData(options: FakeOptions): TemplateData {
  return {
    pages: (options.pages ?? DEFAULT_PAGES).map((components, i) => withGrid(components, options.backgrounds?.[i])),
    pageIds: options.pageIds ?? options.pages?.map((_, i) => `p${i}`) ?? DEFAULT_PAGE_IDS,
    sidebar: options.sidebar ?? SIDEBAR,
    theme: options.theme ?? defaultTheme,
    images: options.images ?? {},
    effects: { pageTransition: "slide", press: "lighten", ...options.effects },
  };
}

/** What the fake recorded, read back with `calls(page)`. */
export type FakeCall = { cmd: string; args: unknown };

/**
 * Installs a stand-in for the Tauri backend before the page loads: the same
 * `window.__TAURI_INTERNALS__` shape `mockIPC` in `@tauri-apps/api/mocks`
 * (2.12.5) fills. It answers the panel commands with its pages (three by
 * default), a lock and a sidebar, like `Panel` in crates/plinth-tauri/src/panel.rs: a refused swipe
 * or press answers with the unchanged view and the transition `"none"`. A
 * press seen on a view that is no longer on screen (its `viewKey`) is
 * refused; one on the view on screen acts by the button's `appAction`, and
 * only on the page shown or the sidebar. A new template is a new
 * `generation`. A unit test replays
 * Rust's recorded answers against it. The pages, the sidebar and the
 * theme are built here, in Node, and handed to the page as an argument.
 * `template_images` answers with `options.images`. `list_displays` answers
 * with `options.displays`; `set_display_settings`, `set_key_size` and
 * `set_layout` keep what they get and answer with all the settings, `Medium`
 * keys and `fill` at first, as `display_settings` does after. Every listener is kept
 * with its event, so `emitPanelChanged` can change the template and fire
 * `panel-changed`, and `emitTemplateError` fire `template-error`, as the
 * tray does.
 */
export async function installFakeBackend(page: Page, options: FakeOptions = {}): Promise<void> {
  await page.addInitScript(fakeWindow, fakeSetup(options));
}

/** What the fake backend starts from: `options` with the defaults filled in, as the page gets them. */
export type FakeSetup = Pick<FakeOptions, "sidebarSide" | "failPress"> & {
  data: TemplateData;
  displays: Display[];
  grid: KeyGrid;
};

/** The setup of a fake backend for `options`. */
export function fakeSetup(options: FakeOptions = {}): FakeSetup {
  return {
    sidebarSide: options.sidebarSide,
    failPress: options.failPress,
    data: templateData(options),
    displays: options.displays ?? DEFAULT_DISPLAYS,
    grid: options.grid ?? DEFAULT_GRID,
  };
}

/**
 * Puts the fake backend for `setup` on `w`, the page's `window` by default:
 * `__TAURI_INTERNALS__` and the hooks `emitPanelChanged`, `emitTemplateError`
 * and `calls` use. Self-contained: Playwright sends its source to the page, so
 * it may only use its arguments and globals.
 */
export function fakeWindow(
  setup: FakeSetup,
  w: Record<string, unknown> = window as unknown as Record<string, unknown>,
): void {
  let data = setup.data;
  const state = { generation: 1, page: 0, locked: false, sidebarSide: setup.sidebarSide ?? "right" };
  const calls: { cmd: string; args: unknown }[] = [];
  let displaySettings: DisplaySettings = {
    monitor: null,
    fullScreen: false,
    keySize: "medium",
    layout: "fill",
  };

  /** The key of the view on screen: always a page of the root deck, named by its id. */
  const key = () => {
    const ids = data.pageIds;
    return `root/${ids[state.page]}`;
  };

  /**
   * Whether a press on `c` now would do what it says, as Rust's gate decides:
   * quitting and going to a page need the lock off, a page forward or back
   * also a page there; the rest is always available.
   */
  const available = (c: ComponentDto): boolean => {
    switch (c.appAction) {
      case "quit":
      case "go_to_page":
        return !state.locked;
      case "next_page":
        return !state.locked && state.page < data.pages.length - 1;
      case "prev_page":
        return !state.locked && state.page > 0;
      default:
        return true;
    }
  };
  /** `components` with `enabled` as the state on screen gives it. */
  const gated = (components: ComponentDto[]) => components.map((c) => ({ ...c, enabled: available(c) }));
  const gatedPage = (page: PageDto) => ({ ...page, components: gated(page.components) });

  const view = (transition: NavTransition = "none") => ({
    generation: state.generation,
    view: {
      key: key(),
      location: { deck: "root", pageIndex: state.page, pageCount: data.pages.length },
      page: gatedPage(data.pages[state.page]),
    },
    transition,
    locked: state.locked,
    sidebar: gated(data.sidebar),
    sidebarSide: state.sidebarSide,
    theme: data.theme,
    // `motion.page-transition` of the default theme.
    pageTransitionMs: 200,
    effects: data.effects,
    grid: setup.grid,
  });

  const callbacks = new Map<number, (payload: unknown) => void>();
  let nextId = 1;
  /** Callback id → event name of the listeners still registered. */
  const listeners = new Map<number, string>();

  /** Fires `event` with `payload` at its listeners, and only at them. */
  const emit = (event: string, payload: unknown) => {
    for (const [id, name] of listeners) {
      if (name === event) callbacks.get(id)?.({ event, id, payload });
    }
  };

  /**
   * A page forward (`1`) or back (`-1`), unless the lock is on or it is the
   * last or the first page. Whether the page changed.
   */
  const turnPage = (step: 1 | -1): boolean => {
    const target = state.page + step;
    if (state.locked || target < 0 || target >= data.pages.length) return false;
    state.page = target;
    return true;
  };

  /** The view after a page forward or back, and its transition if it moved. */
  const turned = (step: 1 | -1) => view(turnPage(step) ? (step === 1 ? "next" : "prev") : "none");

  const internals = {
    transformCallback(callback: (payload: unknown) => void) {
      const id = nextId++;
      callbacks.set(id, callback);
      return id;
    },
    unregisterCallback(id: number) {
      callbacks.delete(id);
    },
    async invoke(cmd: string, args: Record<string, unknown> = {}) {
      calls.push({ cmd, args });
      switch (cmd) {
        case "render_state":
          return view();
        case "template_images":
          return data.images;
        case "navigate": {
          const { kind } = args.intent as NavIntent;
          if (kind === "nextPage") return turned(1);
          if (kind === "prevPage") return turned(-1);
          throw new Error(`the fake does not support ${kind}`);
        }
        case "press": {
          // A press seen on a view that has gone changes nothing, as Rust checks it first.
          if (args.viewKey !== key()) return view();
          if (setup.failPress && args.componentId === setup.failPress.componentId) {
            throw setup.failPress.error;
          }
          // Only what is on screen can be pressed: the page shown and the sidebar.
          const pressed = [...(data.pages[state.page]?.components ?? []), ...data.sidebar].find(
            (c) => c.id === args.componentId,
          );
          switch (pressed?.appAction) {
            case "toggle_lock":
              state.locked = !state.locked;
              break;
            case "switch_sidebar":
              state.sidebarSide = state.sidebarSide === "left" ? "right" : "left";
              break;
            case "next_page":
              return turned(1);
            case "prev_page":
              return turned(-1);
            case "go_to_page":
              // The view does not say which page the button goes to.
              throw new Error("the fake cannot press go_to_page");
          }
          return view();
        }
        case "list_displays":
          return setup.displays;
        case "display_settings":
          return displaySettings;
        case "set_display_settings": {
          const { monitor, fullScreen } = args as Pick<DisplaySettings, "monitor" | "fullScreen">;
          displaySettings = { ...displaySettings, monitor, fullScreen };
          return displaySettings;
        }
        case "set_key_size":
          displaySettings = { ...displaySettings, keySize: (args as { keySize: KeySize }).keySize };
          return displaySettings;
        case "set_layout":
          displaySettings = { ...displaySettings, layout: (args as { layout: LayoutMode }).layout };
          return displaySettings;
        // The event id is the handler's callback id, as `mockIPC` does.
        case "plugin:event|listen": {
          const { event, handler } = args as { event: string; handler: number };
          listeners.set(handler, event);
          return handler;
        }
        case "plugin:event|unlisten":
          listeners.delete((args as { eventId: number }).eventId);
          return null;
        default:
          throw new Error(`unexpected command ${cmd}`);
      }
    },
  };

  w.__TAURI_INTERNALS__ = internals;
  // `unlisten` in @tauri-apps/api/event drops the callback here first.
  w.__TAURI_EVENT_PLUGIN_INTERNALS__ = {
    unregisterListener(_event: string, id: number) {
      callbacks.delete(id);
    },
  };
  w.__plinthCalls = calls;
  /** A new template on the backend, a new generation on page 0 and unlocked, announced like the tray does. */
  w.__plinthChangeTemplate = (next: TemplateData) => {
    data = next;
    state.generation += 1;
    state.page = 0;
    state.locked = false;
    emit("panel-changed", null);
  };
  /** A template picked in the tray that did not load: the backend keeps its own. */
  w.__plinthTemplateError = (error: unknown) => emit("template-error", error);
}

/**
 * Switches the fake backend to the template of `next` (its pages, sidebar,
 * theme, images and effects; the defaults for what it leaves out) and fires
 * `panel-changed`, as picking a template in the tray does.
 */
export async function emitPanelChanged(page: Page, next: FakeOptions = {}): Promise<void> {
  await page.evaluate(
    (data) => (window as unknown as { __plinthChangeTemplate: (d: TemplateData) => void }).__plinthChangeTemplate(data),
    templateData(next),
  );
}

/**
 * Fires `template-error` with `error`, as picking a template in the tray that
 * does not load does. The backend keeps its template.
 */
export async function emitTemplateError(page: Page, error: TemplateError): Promise<void> {
  await page.evaluate(
    (payload) => (window as unknown as { __plinthTemplateError: (e: TemplateError) => void }).__plinthTemplateError(payload),
    error,
  );
}

/** Everything the UI asked the fake backend, in order. */
export function calls(page: Page): Promise<FakeCall[]> {
  return page.evaluate(() => (window as unknown as { __plinthCalls: FakeCall[] }).__plinthCalls);
}
