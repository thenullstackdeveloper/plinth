import { type ReactNode, useLayoutEffect } from "react";

import type { ThemeVars } from "../adapters/panelApi";
import { themeStyle } from "../theme";
import defaultTheme from "./fixtures/themes/default.json";

/**
 * The panel window around a story: a `.panel` of the window's size
 * (900×300, `PanelWindowSpec` in crates/plinth-tauri/src/window.rs) carrying a
 * theme, so a component alone sees the same CSS variables it gets in the app.
 * Its transform, which moves nothing, makes it the box of what the app fixes
 * to the window (the layers of the Quit dialog and of a template's error), not
 * the canvas. `contain: layout` would do it too, but would also keep what
 * overflows the frame from making the canvas scroll.
 */
export function PanelFrame({ children, theme = defaultTheme.vars }: { children: ReactNode; theme?: ThemeVars }) {
  return (
    <div className="panel" style={{ width: 900, height: 300, transform: "translate(0, 0)", ...themeStyle(theme) }}>
      {children}
    </div>
  );
}

/**
 * The windows of Plinth a story can live in: a story says which in
 * `parameters.window`. `panel` puts a component in the panel; `app` is the
 * same window for `App`, which draws its own panel in it.
 */
export type StoryWindow = "panel" | "app" | "settings" | "import";

/**
 * The width of the windows that are not the panel, from `settings_window_spec`
 * and `import_window_spec` in crates/plinth-tauri/src/window.rs. Their height
 * is their content's: the settings view asks its window for it.
 */
const WINDOW_WIDTHS: Record<Exclude<StoryWindow, "panel" | "app">, number> = { settings: 480, import: 560 };

/**
 * A story inside its window, with the theme: the panel frame for the panel,
 * and for the other windows a frame of their width that only carries the
 * theme, as the `<main>` they render brings its own background. With `canvas`,
 * the canvas around the window takes the theme's raised surface, as
 * Storybook's own window does, instead of white.
 */
export function StoryFrame({
  children,
  theme = defaultTheme.vars,
  window = "panel",
  canvas = false,
}: {
  children: ReactNode;
  theme?: ThemeVars;
  window?: StoryWindow;
  canvas?: boolean;
}) {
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
  // The panel window with nothing in it: App's <main> fills its one cell, as
  // it fills the window in the app, and what App fixes to the window is
  // fixed to it, as in PanelFrame. The window has a page's own colours, as
  // index.html gives it none: what App draws outside its panel shows on them.
  if (window === "app")
    return (
      <div
        style={{
          display: "grid",
          width: 900,
          height: 300,
          transform: "translate(0, 0)",
          backgroundColor: "Canvas",
          color: "CanvasText",
          ...themeStyle(theme),
        }}
      >
        {children}
      </div>
    );
  return <div style={{ width: WINDOW_WIDTHS[window], ...themeStyle(theme) }}>{children}</div>;
}
