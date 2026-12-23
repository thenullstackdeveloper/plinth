import { defineConfig } from "@playwright/test";

import base from "./playwright.config.ts";

/**
 * Measures, out of the test suite: what the panel costs to draw in Chromium,
 * the engine of WebView2, against the same built UI and `vite preview` server
 * as the end-to-end tests. Run with
 * `pnpm --dir ui exec playwright test -c playwright.perf.config.ts`; each
 * script writes its numbers to the console.
 */
export default defineConfig({
  ...base,
  testDir: "e2e/perf",
  testMatch: "*.perf.ts",
  // A pass takes seconds of swiping; two of them and the build fit easily.
  timeout: 120_000,
});
