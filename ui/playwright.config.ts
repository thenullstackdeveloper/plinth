import { defineConfig, devices } from "@playwright/test";

declare const process: { env: Record<string, string | undefined> };

/** Most of what takes the tests of the editor so long: each thing it can show, looked at in each language. These are in a part of their own. */
const LOOKS = /nothing_is_cut\w* in (en|es|pt-BR|fr|de|pl)\b/;
/** What takes longest, in parts: `ui/scripts/parts.test.mjs` checks that together they are all the tests, each once. */
const PARTS: Record<string, { testMatch?: string; testIgnore?: string[]; grep?: RegExp; grepInvert?: RegExp }> = {
  looks: { testMatch: "editor.e2e.ts", grep: LOOKS },
  editor: { testMatch: "editor.e2e.ts", grepInvert: LOOKS },
  settings: { testMatch: "settings.e2e.ts" },
  rest: { testIgnore: ["editor.e2e.ts", "settings.e2e.ts"] },
};
/** Which part to run. All of them without it. */
const part = process.env.PLINTH_PART;
if (part && !(part in PARTS)) throw new Error(`PLINTH_PART: there is no part «${part}».`);

/**
 * End-to-end tests of the built UI in Chromium, the engine of WebView2 (the
 * panel's webview on Windows). They cover what jsdom cannot: layout, hit
 * testing, text selection and real mouse drags. The Rust backend is replaced
 * by `e2e/fakeBackend.ts`; its logic has its own Rust tests.
 */
export default defineConfig({
  testDir: "e2e",
  testMatch: "*.e2e.ts",
  ...(part && PARTS[part]),
  // Those of one file too: the editor's alone take twenty minutes one after another.
  fullyParallel: true,
  forbidOnly: true,
  reporter: "list",
  use: {
    ...devices["Desktop Chrome"],
    baseURL: "http://127.0.0.1:4173",
    // The panel window: `PanelWindowSpec` in crates/plinth-tauri/src/window.rs.
    viewport: { width: 900, height: 300 },
  },
  projects: [{ name: "chromium" }],
  webServer: {
    // The production build, so the stylesheet import in main.tsx is covered too.
    command: "pnpm build && pnpm exec vite preview --host 127.0.0.1 --port 4173 --strictPort",
    url: "http://127.0.0.1:4173",
    reuseExistingServer: false,
  },
});
