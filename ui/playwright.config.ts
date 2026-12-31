import { defineConfig, devices } from "@playwright/test";

declare const process: { env: Record<string, string | undefined> };

/** The files that take longest, each a part of its own. */
const PARTS: Record<string, string> = { editor: "editor.e2e.ts", settings: "settings.e2e.ts" };
/** Which part to run: one of those, or `rest`. All of them without it. */
const part = process.env.PLINTH_PART;
if (part && part !== "rest" && !(part in PARTS)) throw new Error(`PLINTH_PART: there is no part «${part}».`);

/**
 * End-to-end tests of the built UI in Chromium, the engine of WebView2 (the
 * panel's webview on Windows). They cover what jsdom cannot: layout, hit
 * testing, text selection and real mouse drags. The Rust backend is replaced
 * by `e2e/fakeBackend.ts`; its logic has its own Rust tests.
 */
export default defineConfig({
  testDir: "e2e",
  testMatch: (part && PARTS[part]) || "*.e2e.ts",
  testIgnore: part === "rest" ? Object.values(PARTS) : [],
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
