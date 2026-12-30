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

/** The panel that follows the application in front, which waits for it to settle at every step. */
const APPLICATIONS = "applications.real.mjs";

/** The buttons of a template changed in the settings, and the keys they send then. */
const EDITOR = "editor.real.mjs";

/**
 * GitHub runs the tests in four parts, each on a computer of its own, and `PLINTH_PART` says which:
 * `seen`, `applications`, `editor`, or `rest`, which is every other file. Without it, all of them.
 */
const part = process.env.PLINTH_PART;
const files = { seen: SEEN, applications: APPLICATIONS, editor: EDITOR, rest: "*.real.mjs" };
if (part && !(part in files)) throw new Error(`PLINTH_PART: there is no part «${part}».`);
const real = {
  name: "real",
  testMatch: part ? files[part] : files.rest,
  testIgnore: part === "rest" ? [SEEN, APPLICATIONS, EDITOR] : [],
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
    ...(part && part !== "seen" ? [] : [{ name: "last", testMatch: "*.last.mjs", dependencies: ["real"] }]),
  ],
});
