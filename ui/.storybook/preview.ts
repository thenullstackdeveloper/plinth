import type { Preview } from "@storybook/react-vite";
import { createElement } from "react";
import { sb } from "storybook/test";

import type { ThemeVars } from "../src/adapters/panelApi";
import "../src/panel.css";
import { PanelFrame } from "../src/testing/PanelFrame";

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
  // Every story inside the panel window with the theme the toolbar picks,
  // `default` until another is chosen. This file is not .tsx, hence createElement.
  decorators: [
    (Story, context) =>
      createElement(PanelFrame, { theme: themes[context.globals.theme as string]?.vars, children: createElement(Story) }),
  ],
  globalTypes: {
    theme: {
      description: "The theme of the panel",
      toolbar: { title: "Theme", icon: "paintbrush", items: Object.keys(themes).sort(), dynamicTitle: true },
    },
  },
  initialGlobals: { theme: "default" },
  parameters: {
    // Fail the story test on accessibility violations.
    a11y: { test: "error" },
  },
};

export default preview;
