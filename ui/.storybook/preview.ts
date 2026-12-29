import type { Preview } from "@storybook/react-vite";
import { createElement } from "react";
import { sb } from "storybook/test";

import type { ThemeVars } from "../src/adapters/panelApi";
import "../src/panel.css";
import "./preview.css";
import { CATALOGUES, TextsProvider } from "../src/texts";
import { LANGUAGES, type UiLanguage } from "../src/texts/languages";
import { StoryFrame, type StoryWindow } from "../src/testing/PanelFrame";

// The Tauri bridge does not exist outside the webview: every export becomes a mock.
sb.mock(import("@tauri-apps/api/core"));
sb.mock(import("@tauri-apps/api/event"));

/**
 * Every theme of the catalogue, by name, from the fixtures Rust generates
 * (`crates/plinth-tauri/tests/generated.rs`): `themes/default.json` is `default`.
 */
const themes: Record<string, { vars: ThemeVars }> = Object.fromEntries(
  Object.entries(
    import.meta.glob<{ vars: ThemeVars }>("../src/testing/fixtures/themes/*.json", { eager: true, import: "default" }),
  ).map(([path, fixture]) => [path.replace(/^.*\/(.+)\.json$/, "$1"), fixture]),
);

const preview: Preview = {
  // Every story inside its window (`parameters.window`, the panel unless it
  // says otherwise), with its `parameters.caption` under it, and with the
  // theme the toolbar picks, `default` until another is chosen. A story alone
  // paints the canvas around it; a docs page keeps its own. This file is not
  // .tsx, hence createElement.
  decorators: [
    (Story, context) =>
      createElement(StoryFrame, {
        theme: themes[context.globals.theme as string]?.vars,
        window: context.parameters.window as StoryWindow | undefined,
        caption: context.parameters.caption as string | undefined,
        canvas: context.viewMode === "story",
        children: createElement(Story),
      }),
    // In the language of the toolbar, or in the story's own (`parameters.language`).
    (Story, context) =>
      createElement(TextsProvider, {
        language: (context.parameters.language ?? context.globals.language ?? "en") as UiLanguage,
        children: createElement(Story),
      }),
  ],
  globalTypes: {
    language: {
      description: "The language of Plinth",
      toolbar: {
        title: "Language",
        icon: "globe",
        items: LANGUAGES.filter(({ tag }) => tag in CATALOGUES).map(({ tag, name }) => ({ value: tag, title: name })),
        dynamicTitle: true,
      },
    },
    theme: {
      description: "The theme of the panel",
      toolbar: { title: "Theme", icon: "paintbrush", items: Object.keys(themes).sort(), dynamicTitle: true },
    },
  },
  initialGlobals: { theme: "default", language: "en" },
  parameters: {
    // Fail the story test on accessibility violations.
    a11y: { test: "error" },
  },
};

export default preview;
