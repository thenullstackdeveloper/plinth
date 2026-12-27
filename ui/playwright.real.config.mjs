import { defineConfig } from "@playwright/test";

// These tests open the real panel, a Notepad in front of it, and use the
// mouse, a finger and the keys: on GitHub that computer is nobody's.
if (!process.env.GITHUB_ACTIONS && process.env.PLINTH_TAKES_OVER_THIS_PC !== "1") {
  throw new Error(
    "These tests take over the computer: they open windows, move the mouse and press keys, and lock the session at the end. " +
      "GitHub runs them on every push. To run them here, set PLINTH_TAKES_OVER_THIS_PC=1.",
  );
}

/** What takes longest: the panel nobody sees. The lock of the session goes with it. */
const SEEN = "seen.real.mjs";

/**
 * GitHub runs the tests in two halves, each on a computer of its own, and `PLINTH_HALF` says which:
 * `seen`, or `rest`, which is every other file. Without it, all of them.
 */
const half = process.env.PLINTH_HALF;
if (half && !["seen", "rest"].includes(half)) throw new Error(`PLINTH_HALF: there is no half «${half}».`);
const real = {
  name: "real",
  testMatch: half === "seen" ? SEEN : "*.real.mjs",
  testIgnore: half === "rest" ? SEEN : [],
};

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
    real,
    ...(half === "rest" ? [] : [{ name: "last", testMatch: "*.last.mjs", dependencies: ["real"] }]),
  ],
});
