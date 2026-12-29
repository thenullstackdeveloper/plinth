import { type ReactNode, useLayoutEffect } from "react";

import type { ThemeVars } from "../adapters/panelApi";
import { themeStyle } from "../theme";
import defaultTheme from "./fixtures/themes/default.json";

/**
 * The panel window around a story: a `.panel` of the window's size
 * (900×300, `PanelWindowSpec` in crates/plinth-tauri/src/window.rs), or of `size`, carrying a
 * theme, so a component alone sees the same CSS variables it gets in the app.
 * Its transform, which moves nothing, makes it the box of what the app fixes
 * to the window (the layers of the Quit dialog and of a template's error), not
 * the canvas. `contain: layout` would do it too, but would also keep what
 * overflows the frame from making the canvas scroll.
 */
export function PanelFrame({
  children,
  theme = defaultTheme.vars,
  size = { width: 900, height: 300 },
}: {
  children: ReactNode;
  theme?: ThemeVars;
  size?: { width: number; height: number };
}) {
  return (
    <div className="panel" style={{ ...size, transform: "translate(0, 0)", ...themeStyle(theme) }}>
      {children}
    </div>
  );
}

/**
 * The windows of Plinth a story can live in: a story says which in
 * `parameters.window`. `panel` puts a component in the panel, and `display` in
 * a panel in full screen on a small touch screen; `app` is the window of
 * `panel` for `App`, which draws its own panel in it.
 */
export type StoryWindow = "panel" | "display" | "app" | "settings" | "import";

/** The size `App` has for its `<main>` in each window it draws whole: `panel_window_spec` and `settings_window_spec` in crates/plinth-tauri/src/window.rs. */
const WINDOW_SIZES = { app: { width: 900, height: 300 }, settings: { width: 1040, height: 660 } };

/** The touch screen of `display`. */
const DISPLAY_SIZE = { width: 1920, height: 480 };

/** The width of the import window, from `import_window_spec` there. A story of it is as tall as its content. */
const IMPORT_WIDTH = 560;

/**
 * A story inside its window, with the theme: the panel frame for the panel,
 * a frame of the window's size for `App` and Plinth settings, and for the
 * import window one of its width. Those only carry the theme, as the `<main>`
 * they render brings its own background. With `canvas`,
 * the canvas around the window takes the theme's raised surface, as
 * Storybook's own window does, instead of white. A `caption` is read under the
 * window, on that surface.
 */
export function StoryFrame({ caption, ...story }: StoryInWindow & { caption?: string }) {
  if (caption === undefined) return <WindowOf {...story} />;
  return (
    <>
      <WindowOf {...story} />
      <p style={{ font: "14px/1.5 system-ui, sans-serif", color: (story.theme ?? defaultTheme.vars)[TEXT] }}>{caption}</p>
    </>
  );
}

/** The colour of a text on the theme's raised surface. */
const TEXT = "--plinth-color-text-default";

interface StoryInWindow {
  children: ReactNode;
  theme?: ThemeVars;
  window?: StoryWindow;
  canvas?: boolean;
}

/** A story inside its window, as `StoryFrame` says. */
function WindowOf({
  children,
  theme = defaultTheme.vars,
  window = "panel",
  canvas = false,
}: StoryInWindow) {
  const background = theme["--plinth-color-surface-raised"];
  useLayoutEffect(() => {
    if (!canvas || background === undefined) return;
    const previous = document.body.style.backgroundColor;
    document.body.style.backgroundColor = background;
    return () => {
      document.body.style.backgroundColor = previous;
    };
  }, [canvas, background]);
  if (window === "panel") return <PanelFrame theme={theme}>{children}</PanelFrame>;
  if (window === "display")
    return (
      <PanelFrame theme={theme} size={DISPLAY_SIZE}>
        {children}
      </PanelFrame>
    );
  // The window with nothing in it: App's <main> fills its one cell, and never
  // outgrows it, as it fills the window in the app, and what App fixes to the window is
  // fixed to it, as in PanelFrame. The window has a page's own colours, as
  // index.html gives it none: what App draws outside its panel shows on them.
  if (window === "app" || window === "settings")
    return (
      <div
        style={{
          display: "grid",
          gridTemplate: "minmax(0, 1fr) / minmax(0, 1fr)",
          ...WINDOW_SIZES[window],
          transform: "translate(0, 0)",
          backgroundColor: "Canvas",
          color: "CanvasText",
          ...themeStyle(theme),
        }}
      >
        {children}
      </div>
    );
  return <div style={{ width: IMPORT_WIDTH, ...themeStyle(theme) }}>{children}</div>;
}
