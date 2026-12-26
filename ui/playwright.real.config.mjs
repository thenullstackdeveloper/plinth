import { defineConfig } from "@playwright/test";

// These tests open the real panel, a Notepad in front of it, and use the
// mouse, a finger and the keys: on GitHub that computer is nobody's.
if (!process.env.GITHUB_ACTIONS && process.env.PLINTH_TAKES_OVER_THIS_PC !== "1") {
  throw new Error(
    "These tests take over the computer: they open windows, move the mouse and press keys, and lock the session at the end. " +
      "GitHub runs them on every push. To run them here, set PLINTH_TAKES_OVER_THIS_PC=1.",
  );
}

/**
 * Tests of the real Plinth on Windows: the test build of `plinth-tauri`, driven through the
 * debugging port of its WebView2. There is one mouse and one window in front, so one at a time;
 * and a second try would hide a key that is lost once in a while, so no retries.
 *
 * `last` locks the session, and nothing can be pressed after that: it runs once all of `real` has passed.
 */
export default defineConfig({
  testDir: "e2e/real",
  outputDir: "../target/real-panel/results",
  forbidOnly: true,
  workers: 1,
  retries: 0,
  timeout: 60_000,
  reporter: "list",
  projects: [
    { name: "real", testMatch: "*.real.mjs" },
    { name: "last", testMatch: "*.last.mjs", dependencies: ["real"] },
  ],
});
