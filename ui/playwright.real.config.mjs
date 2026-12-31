import { defineConfig } from "@playwright/test";

// These tests open the real panel, a Notepad in front of it, and use the
// mouse, a finger and the keys: on GitHub that computer is nobody's.
if (!process.env.GITHUB_ACTIONS && process.env.PLINTH_TAKES_OVER_THIS_PC !== "1") {
  throw new Error(
    "These tests take over the computer: they open windows, move the mouse and press keys, and lock the session at the end. " +
      "GitHub runs them on every push. To run them here, set PLINTH_TAKES_OVER_THIS_PC=1.",
  );
}

/** The editor and the templates in each language, with the letters of Windows. Those of the panel go with the rest of the settings. */
const LETTERS = /_fits_with_the_letters_of_windows /;

/**
 * GitHub runs the tests in parts, each on a computer of its own that takes four minutes to be ready, and `PLINTH_PART` says
 * which: what takes longest is apart, and what takes little goes with what leaves it room. Without it, all of them.
 * `ui/scripts/parts.test.mjs` checks that together they are all the tests, each once.
 *
 * - `seen`: the panel nobody sees, with the lock of the session, which has to be the last thing; and the keys, what a template
 *   costs, the start and the themes.
 * - `applications`: the panel that follows the application in front, which waits for it to settle at every step.
 * - `editor`: the buttons of a template changed in the settings, and the keys they send then.
 * - `letters`: the editor and the templates in each language, with the letters of Windows.
 * - `settings`: the rest of the settings.
 * - `rest`: every other file.
 */
const PARTS = {
  seen: { testMatch: ["seen.real.mjs", "keys.real.mjs", "measure.real.mjs", "startup.real.mjs", "themes.real.mjs"] },
  applications: { testMatch: ["applications.real.mjs"] },
  editor: { testMatch: ["editor.real.mjs"], grepInvert: LETTERS },
  letters: { testMatch: ["editor.real.mjs"], grep: LETTERS },
  settings: { testMatch: ["settings.real.mjs"] },
};
const part = process.env.PLINTH_PART;
if (part && part !== "rest" && !(part in PARTS)) throw new Error(`PLINTH_PART: there is no part «${part}».`);
const real = {
  name: "real",
  testMatch: "*.real.mjs",
  ...(part === "rest" ? { testIgnore: Object.values(PARTS).flatMap(({ testMatch }) => testMatch) } : part && PARTS[part]),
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
