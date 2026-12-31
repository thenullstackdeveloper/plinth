import type { ComponentDto, Location, PageDto, RenderView } from "../adapters/panelApi";
import defaultTheme from "./fixtures/themes/default.json";

/** A game component for tests, in the cell `at` (the first one by default). */
export function component(
  id: string,
  label: string | null = id,
  at: { row: number; col: number } = { row: 0, col: 0 },
): ComponentDto {
  return { id, row: at.row, col: at.col, label, actionKind: "game", appAction: null, enabled: true };
}

/** `component` over `rowSpan` rows and `colSpan` columns from its cell, sent only when more than 1, as Rust does. */
export function spanning(component: ComponentDto, rowSpan: number, colSpan: number): ComponentDto {
  return { ...component, ...(rowSpan > 1 && { rowSpan }), ...(colSpan > 1 && { colSpan }) };
}

/** `component` with the image of id `imageId`, a key of the store's `images`. */
export function withImage(component: ComponentDto, imageId: string): ComponentDto {
  return { ...component, imageId };
}

/** `component` with the icon of id `iconId`, a key of the store's `images`. */
export function withIcon(component: ComponentDto, iconId: string): ComponentDto {
  return { ...component, iconId };
}

/** `component` with a long press, `enabled` as Rust says, `true` by default. */
export function withLongPress(component: ComponentDto, enabled = true): ComponentDto {
  return { ...component, longPress: { enabled } };
}

/** A button that holds a key, in the cell `at`; `held` when Rust says its key is down now. */
export function holdComponent(
  id: string,
  label: string,
  held: boolean,
  at: { row: number; col: number } = { row: 0, col: 0 },
): ComponentDto {
  return {
    id,
    row: at.row,
    col: at.col,
    label,
    actionKind: "hold",
    appAction: null,
    enabled: true,
    ...(held && { active: { kind: "hold" } }),
  };
}

/** `component` with its label hidden from view; it stays the button's name. */
export function hidingLabel(component: ComponentDto): ComponentDto {
  return { ...component, hideLabel: true };
}

/** An app component (sidebar button) for tests, in `row` of the sidebar. */
export function appComponent(id: string, label: string, appAction: string, row = 0): ComponentDto {
  const button: ComponentDto = { id, row, col: 0, label, actionKind: "app", appAction, enabled: true };
  // Rust sends the one that quits in its red.
  return appAction === "quit" ? { ...button, style: defaultTheme.quit } : button;
}

/** The components side by side in one row: `row` fixed and `col` 0, 1, 2… in order. */
export function inRow(components: ComponentDto[], row = 0): ComponentDto[] {
  return components.map((c, col) => ({ ...c, row, col }));
}

/** A page with its grid size, as Rust computes it: the largest `row + rowSpan` and `col + colSpan`. */
function page(components: ComponentDto[]): PageDto {
  const end = (pick: (c: ComponentDto) => number) => Math.max(0, ...components.map(pick));
  return {
    components,
    rows: end((c) => c.row + (c.rowSpan ?? 1)),
    cols: end((c) => c.col + (c.colSpan ?? 1)),
  };
}

/**
 * A render view for tests, of a root deck with one entry of `pages` per page,
 * with the default theme. Its `view` is the page `at` (0 when absent); with
 * no pages, an empty page, for the sidebar's stories. Its location has the
 * `trail` and `pageName` given, none and `null` when absent.
 */
export function viewWith(
  pages: ComponentDto[][],
  overrides: Partial<RenderView> & { at?: number; trail?: Location["trail"]; pageName?: string | null } = {},
): RenderView {
  const { at = 0, trail = [], pageName = null, ...rest } = overrides;
  const all = pages.map(page);
  return {
    generation: 1,
    // What Rust sends for a template that does not say its language, unless given.
    language: null,
    view: {
      key: `root/p${at}`,
      location: { deck: "root", pageIndex: at, pageCount: Math.max(all.length, 1), trail, pageName },
      page: all[at] ?? { components: [], rows: 0, cols: 0 },
    },
    transition: "none",
    locked: false,
    sidebar: [],
    // The indicator strip, as a template with more than one page has it, unless given.
    sidebarIndicator: true,
    sidebarSide: "right",
    // What Rust sends for a template without `theme`.
    themeName: "default",
    theme: defaultTheme.vars,
    // `motion.page-transition.duration` in themes/default.json.
    pageTransitionMs: 200,
    // What Rust sends for a template without `effects`.
    effects: { pageTransition: "slide", press: "lighten", longPress: "fill", hold: "glow", loop: "pulse" },
    // The default gesture times, in every template.
    gestures: { longPressMs: 400, doubleTapMs: 300 },
    // What 80px keys, a theme's own, give in the 900×300 window, filling the page area.
    grid: { cols: 8, rows: 3, keySize: 80, mode: "fill" },
    // What Rust sends before the user chooses: the panel always animates.
    motion: "always",
    // What Rust sends before the user chooses: the pictures move as they are drawn.
    movingPictures: "quality",
    // What Rust sends before the user chooses: the mouse is kept off the panel.
    mouseGuard: true,
    // No `panelBackgroundId` unless given: Rust leaves it out for a template without `panel_background`.
    ...rest,
    // What Rust sends for a template without `swipe_disabled_when_locked`, unless given.
    canSwipe: rest.canSwipe ?? !(rest.locked ?? false),
  };
}
