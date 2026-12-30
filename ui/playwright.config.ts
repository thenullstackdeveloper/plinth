import { defineConfig, devices } from "@playwright/test";

declare const process: { env: Record<string, string | undefined> };

/** The files of the settings, which take as long as all the others. */
const SETTINGS = ["settings.e2e.ts", "editor.e2e.ts"];
/** Which of the two parts to run: `settings` or `rest`. All of them without it. */
const part = process.env.PLINTH_PART;
if (part && part !== "settings" && part !== "rest") throw new Error(`PLINTH_PART: there is no part «${part}».`);

/**
 * End-to-end tests of the built UI in Chromium, the engine of WebView2 (the
 * panel's webview on Windows). They cover what jsdom cannot: layout, hit
 * testing, text selection and real mouse drags. The Rust backend is replaced
 * by `e2e/fakeBackend.ts`; its logic has its own Rust tests.
 */
export default defineConfig({
  testDir: "e2e",
  testMatch: part === "settings" ? SETTINGS : "*.e2e.ts",
  testIgnore: part === "rest" ? SETTINGS : [],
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
