import { defineConfig, devices } from "@playwright/test";

import base from "./playwright.config.ts";

/**
 * Checks, out of the test suite: the chip behind an icon in Firefox, with the
 * same tests the suite runs in Chromium, the engine of WebView2, against the
 * same built UI and `vite preview` server. Run with
 * `pnpm --dir ui exec playwright test -c playwright.firefox.config.ts`; it
 * needs Playwright's Firefox, which the suite and the CI do not.
 */
export default defineConfig({
  ...base,
  testMatch: "chip.e2e.ts",
  use: { ...base.use, ...devices["Desktop Firefox"], viewport: base.use?.viewport },
  projects: [{ name: "firefox" }],
});
