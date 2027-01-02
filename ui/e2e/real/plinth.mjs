// Starts the test build of Plinth on a data folder of its own, with one template, and closes it.
import { spawn } from "node:child_process";
import { cpSync, existsSync, mkdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { connect } from "node:net";
import { basename, dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

import { chromium } from "@playwright/test";

import { isRunning, kill, panelWindow } from "./windows.mjs";

const TARGET = join(dirname(fileURLToPath(import.meta.url)), "..", "..", "..", "target");

/** The test build: `cargo build -p plinth-tauri --features custom-protocol,test-mode`. */
export const EXE = resolve(process.env.PLINTH_EXE ?? join(TARGET, "debug", "plinth-tauri.exe"));

/** The same program without `test-mode`, as it is published. */
export const NORMAL_EXE = join(TARGET, "debug", "plinth-normal.exe");

/** Where the data folders and the pictures of the tests go. */
export const DATA_ROOT = join(TARGET, "real-panel");
mkdirSync(DATA_ROOT, { recursive: true });

// The port WebView2 opens for whoever tests. Plinth never opens it: the variable below does, or,
// where WebView2 does not read it, the policy that windows.yml writes with this same number.
const PORT = 9333;

const sleep = (ms) => new Promise((done) => setTimeout(done, ms));

/** Waits until `condition` gives something true, and returns it; after `ms`, throws `why`. */
const until = async (condition, ms, why) => {
  const end = Date.now() + ms;
  for (;;) {
    const value = await condition();
    if (value) return value;
    if (Date.now() > end) throw new Error(typeof why === "function" ? why() : why);
    await sleep(100);
  }
};

const portIsOpen = () =>
  new Promise((done) => {
    const socket = connect(PORT, "127.0.0.1");
    const answer = (open) => {
      socket.destroy();
      done(open);
    };
    socket.once("connect", () => answer(true));
    socket.once("error", () => answer(false));
  });

let folders = 0;

/**
 * Starts Plinth with the template in the folder `template`, and waits for its panel. `templates` are
 * the folders of others it has too. `files` are texts written last in its data folder, by their path there. With `record`, it writes its keys and
 * launchers down instead, and `recorded()` gives them. With `settings`, its settings window opens too:
 * `settingsPage`, with its map drawn. `language` is the list of languages of Windows it is told, `en-US` unless a test
 * says others. `displays` are the two it takes for those of the computer, that of the panel and the main one, as
 * `madeUp` writes them, with the panel counted as full screen on the first. `script` is
 * what its pages run before anything of their own. `restart(meanwhile)` closes it, waits for
 * `meanwhile()` if there is one, opens it again on the same data, in a Windows in `language` if it is given, and gives what this gives. `pickInTray(id)` picks an item of the tray's menu, and `trayTemplates()` says
 * its templates, which one is checked and whether each can be picked, `enabled`. `trayItems()` says the items under them,
 * the text of each by its id, and `traySubmenu()` the text of the submenu of the templates and of every line in it but
 * its separators. `stop()`, of any of them, ends the last one and deletes the data.
 */
export async function startPlinth({
  template,
  templates = [],
  prefs = {},
  launchers,
  files = {},
  record = false,
  settings = false,
  language = "en-US",
  displays,
  script,
}) {
  if (await portIsOpen()) throw new Error(`Something listens on port ${PORT} already.`);
  folders += 1;
  const dir = join(DATA_ROOT, `data-${process.pid}-${folders}`);
  const name = basename(template);
  for (const folder of [template, ...templates]) {
    cpSync(folder, join(dir, "templates", basename(folder)), { recursive: true });
  }
  const saved = {
    sidebar_side: "right",
    last_template: `${name}/`,
    monitor: null,
    full_screen: false,
    key_size: "small",
    keep_mouse_off: false,
    keep_windows_off: false,
    ...prefs,
  };
  writeFileSync(join(dir, "prefs.json"), JSON.stringify(saved));
  if (launchers) writeFileSync(join(dir, "launchers.json"), JSON.stringify(launchers));
  for (const [path, text] of Object.entries(files)) writeFileSync(join(dir, path), text);

  let current;
  let stopped;
  const forget = () => rmSync(dir, { recursive: true, force: true, maxRetries: 20, retryDelay: 250 });
  const stop = () => (stopped ??= current.close().finally(forget));
  let system = language;
  const start = async () => {
    current = await open({ dir, record, settings, language: system, displays, script });
    return { ...current, stop, restart };
  };
  const restart = async (meanwhile, { language: next } = {}) => {
    await current.close();
    system = next ?? system;
    await meanwhile?.();
    return start();
  };
  try {
    return await start();
  } catch (error) {
    forget();
    throw error;
  }
}

/** Opens Plinth on the data folder `dir`, and waits for its panel. `close()` ends it and leaves the folder. */
async function open({ dir, record, settings, language, displays, script }) {
  const recordPath = join(dir, "record.txt");
  const scriptPath = join(dir, "page.js");
  if (script) writeFileSync(scriptPath, script);
  const child = spawn(EXE, [], {
    env: {
      ...process.env,
      PLINTH_TEST_DIR: dir,
      ...(record && { PLINTH_TEST_RECORD: recordPath }),
      ...(settings && { PLINTH_TEST_SETTINGS: "1" }),
      ...(displays && { PLINTH_TEST_DISPLAYS: displays }),
      ...(script && { PLINTH_TEST_SCRIPT: scriptPath }),
      PLINTH_TEST_LANGUAGE: language,
      WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: `--remote-debugging-port=${PORT}`,
    },
    stdio: ["pipe", "ignore", "pipe"],
  });
  let said = "";
  child.stderr.setEncoding("utf8").on("data", (text) => (said += text));
  child.stdin.on("error", () => {}); // It ended first.
  const exited = new Promise((done, fail) => {
    child.once("exit", done);
    child.once("error", fail);
  });
  exited.catch(() => {});

  let browser;
  let closed;
  const end = async () => {
    await browser?.close().catch(() => {});
    child.stdin.end();
    const inTime = await Promise.race([exited.then(() => true, () => true), sleep(5_000)]);
    if (!inTime && isRunning(child.pid)) await kill(child.pid);
    await until(async () => !(await portIsOpen()), 10_000, `Port ${PORT} is still open.`);
    if (!inTime) throw new Error("Plinth did not close when its input ended.");
  };
  const close = () => (closed ??= end());

  try {
    let why = "";
    await until(
      async () => {
        if (child.exitCode !== null) throw new Error(`Plinth ended with ${child.exitCode}: ${said}`);
        browser = await chromium.connectOverCDP(`http://127.0.0.1:${PORT}`).catch((e) => {
          why = String(e).split("\n")[0];
        });
        return browser;
      },
      30_000,
      () => `Plinth did not open its debugging port: ${why}\n${said}`,
    );
    const pageOf = (isIt, why) =>
      until(
        () =>
          browser
            .contexts()
            .flatMap((context) => context.pages())
            .find((candidate) => candidate.url().includes("tauri") && isIt(candidate.url())),
        15_000,
        why,
      );
    const page = await pageOf((url) => !url.includes("#"), "Plinth has no panel.");
    await page.waitForSelector(".panel[data-side]", { timeout: 20_000 });
    if (!existsSync(join(dir, "webview"))) {
      throw new Error(`${EXE} is not a test build: it keeps its data somewhere else.`);
    }
    const settingsPage = settings
      ? await pageOf((url) => url.endsWith("#settings"), () => `Plinth has no settings window.\n${said}`)
      : undefined;
    await settingsPage?.waitForSelector("main.settings-window .display-map", { timeout: 20_000 });
    /** What the tray's menu says in the line that starts with `what`. */
    const askTray = async (what) => {
      const before = said.length;
      child.stdin.write("menu\n");
      const line = await until(
        () => said.slice(before).match(new RegExp(`^${what}: (.*)\\n`, "m"))?.[1],
        10_000,
        () => `The tray does not answer.\n${said}`,
      );
      return JSON.parse(line);
    };
    return {
      page,
      settingsPage,
      dir,
      child,
      pickInTray: (id) => void child.stdin.write(`pick ${id}\n`),
      trayItems: async () => Object.fromEntries(await askTray("tray items")),
      traySubmenu: () => askTray("tray submenu"),
      trayTemplates: async () => {
        return (await askTray("tray")).map(([name, checked, enabled]) => ({ name, checked, enabled }));
      },
      hwnd: () => panelWindow(child.pid),
      stderr: () => said,
      recorded: () => readFileSync(recordPath, "utf8"),
      exited,
      close,
    };
  } catch (error) {
    if (isRunning(child.pid)) await kill(child.pid);
    await close().catch(() => {});
    throw error;
  }
}

/**
 * A picture of the panel, to look at: `target/real-panel/shots/<name>.png`. Nothing compares it. It
 * waits for a change of page or a dialog to end its movement; an animated picture never ends.
 */
export async function shot(page, name) {
  await page.waitForFunction(
    () =>
      document.querySelectorAll(".page-slide").length < 2 &&
      document
        .getAnimations()
        .every((each) => each.playState !== "running" || each.effect?.getComputedTiming().iterations === Infinity),
    undefined,
    { timeout: 5_000 },
  );
  await page.screenshot({ path: join(DATA_ROOT, "shots", `${name}.png`) });
}

/** The centre of the button called `name`, in physical pixels of the screen. */
export async function centerOf(page, name) {
  const box = await page.getByRole("button", { name, exact: true }).boundingBox();
  if (!box) throw new Error(`The button ${name} is not on the panel.`);
  const [left, top, scale] = await page.evaluate(() => [screenX, screenY, devicePixelRatio]);
  return {
    x: Math.round((left + box.x + box.width / 2) * scale),
    y: Math.round((top + box.y + box.height / 2) * scale),
  };
}

/**
 * How many times the panel is drawn in `ms`: about 60 a second, and next to none while it is hidden.
 * Only with something that moves on it: with nothing to paint, the count goes on all the same.
 */
export async function drawn(page, ms) {
  const frames = () =>
    page.evaluate(() => {
      if (window.framesDrawn === undefined) {
        window.framesDrawn = 0;
        const next = () => {
          window.framesDrawn += 1;
          requestAnimationFrame(next);
        };
        requestAnimationFrame(next);
      }
      return window.framesDrawn;
    });
  const before = await frames();
  // Timed here: a page that is hidden may be slow with its own timers.
  await sleep(ms);
  return (await frames()) - before;
}

/** Waits until the panel is no longer drawn: it may take a moment after it is hidden. */
export const stopsDrawing = (page) =>
  until(async () => (await drawn(page, 500)) < 3, 15_000, "The panel is still drawn.");

/** Waits until the panel is drawn again. */
export const drawsAgain = (page) =>
  until(async () => (await drawn(page, 500)) > 10, 15_000, "The panel is not drawn again.");
