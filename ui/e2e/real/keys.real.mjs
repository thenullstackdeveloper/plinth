import { spawn } from "node:child_process";
import { createHash } from "node:crypto";
import { existsSync, mkdtempSync, readdirSync, readFileSync, rmSync, statSync } from "node:fs";
import { join } from "node:path";
import { createInterface } from "node:readline";
import { setTimeout as pause } from "node:timers/promises";
import { fileURLToPath } from "node:url";

import { expect, test as base } from "@playwright/test";

import { centerOf, DATA_ROOT, EXE, NORMAL_EXE, shot, startPlinth } from "./plinth.mjs";
import {
  click,
  foreground,
  isRunning,
  kill,
  listeningPorts,
  notepadText,
  openNotepad,
  processTree,
  swipe,
  touch,
} from "./windows.mjs";

const TEMPLATE = fileURLToPath(new URL("./panel", import.meta.url));

/** How long to wait before saying that something did not happen. */
const QUIET_MS = 700;
/** The limit of what types, which a key and a chord take well under a second to do. */
const TYPED = { timeout: 5_000 };
/** The limit of what starts or ends a process. */
const PROCESS = { timeout: 30_000 };

/** The real panel, with a Notepad in front of the other windows. Both are closed even if the test fails. */
const test = base.extend({
  // Playwright reads the first parameter: it has to be a pattern.
  desk: async ({}, use) => {
    const plinth = await startPlinth({ template: TEMPLATE });
    try {
      const notepad = await openNotepad();
      try {
        await use({ page: plinth.page, notepad });
      } finally {
        await kill(notepad.pid);
      }
    } finally {
      await plinth.stop();
    }
  },
});

test.describe.configure({ timeout: 120_000 });

/** Keeps the type of every pointer that goes down on the panel: a finger that came as a mouse would prove nothing. */
async function recordPointers(page) {
  await page.evaluate(() => {
    window.pointersDown = [];
    window.addEventListener("pointerdown", (e) => window.pointersDown.push(e.pointerType), true);
  });
}

function pointers(page) {
  return page.evaluate(() => window.pointersDown);
}

/** The Notepad ends with exactly `text`: it gets there, and nothing more arrives. */
async function expectTyped(notepad, text) {
  await expect.poll(() => notepadText(notepad.hwnd), TYPED).toBe(text);
  await pause(QUIET_MS);
  expect(await notepadText(notepad.hwnd)).toBe(text);
}

/** Presses `Key` and `Chord` with `press`, a pointer of `type`, and expects them in the Notepad in front. */
async function keyAndChord({ page, notepad }, press, type) {
  await recordPointers(page);
  const key = await centerOf(page, "Key");
  const chord = await centerOf(page, "Chord");
  expect(await foreground()).toBe(notepad.hwnd);
  expect(await notepadText(notepad.hwnd)).toBe("");

  await press(key);
  await expect.poll(() => notepadText(notepad.hwnd), TYPED).toBe("m");
  expect(await foreground()).toBe(notepad.hwnd);
  await press(chord);

  // `mA`: the chord's `shift` was down for the `a`, and for it alone.
  await expectTyped(notepad, "mA");
  expect(await foreground()).toBe(notepad.hwnd);
  expect(await pointers(page)).toEqual([type, type]);
}

test("a key and a chord reach the window in front", async ({ desk }) => {
  await keyAndChord(desk, ({ x, y }) => click(x, y), "mouse");
  await shot(desk.page, "mouse");
});

test("a finger does the same", async ({ desk }) => {
  await keyAndChord(desk, ({ x, y }) => touch(x, y, 60), "touch");
  await shot(desk.page, "finger");
});

test("a finger swipes to the next page and sends nothing", async ({ desk: { page, notepad } }) => {
  await recordPointers(page);
  // From one button to another: neither is pressed.
  const from = await centerOf(page, "Key");
  const to = await centerOf(page, "Chord");
  await expect(page.getByRole("img", { name: "Page 1 of 2", exact: true })).toBeVisible();
  // The Notepad does get what a finger types, so its silence later means something.
  await touch(from.x, from.y, 60);
  await expectTyped(notepad, "m");

  await swipe(from.x, from.y, to.x, 250);

  await expect(page.getByRole("img", { name: "Page 2 of 2", exact: true })).toBeVisible();
  await expect(page.getByRole("button", { name: "Other", exact: true })).toBeVisible();
  await shot(page, "swipe");
  await pause(QUIET_MS);
  expect(await notepadText(notepad.hwnd)).toBe("m");
  expect(await foreground()).toBe(notepad.hwnd);
  expect(await pointers(page)).toEqual(["touch", "touch"]);
});

/** Whether the program at `path` holds `text`, as Rust or as Windows writes it. */
function holds(path, text) {
  const bytes = readFileSync(path);
  return bytes.includes(Buffer.from(text, "utf8")) || bytes.includes(Buffer.from(text, "utf16le"));
}

/** This process's environment with only the `PLINTH_…` test variables of `variables`, and no debugging port asked for. */
function environment(variables = {}) {
  const env = { ...process.env, ...variables };
  for (const name of [
    "PLINTH_TEST_DIR",
    "PLINTH_TEST_RECORD",
    "PLINTH_TEST_SETTINGS",
    "WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS",
  ]) {
    if (!(name in variables)) delete env[name];
  }
  return env;
}

/** A new folder for a test, in the folder of the real panel's data. */
function newFolder(name) {
  return mkdtempSync(join(DATA_ROOT, `${name}-`));
}

/** Deletes `dir`, waiting for WebView2 to let go of its files. */
function removeFolder(dir) {
  rmSync(dir, { recursive: true, force: true, maxRetries: 20, retryDelay: 250 });
}

/** The pids of `pid` and of every process under it, once its WebView2 is up. */
async function treeWithWebView(pid) {
  let tree = [];
  await expect
    .poll(async () => {
      tree = await processTree(pid);
      return tree.filter(({ name }) => /webview2/i.test(name)).length;
    }, { ...PROCESS, message: "its WebView2 is up: the browser, the GPU, the network and the page" })
    .toBeGreaterThanOrEqual(4);
  return [...new Set([pid, ...tree.map((process) => process.pid)])];
}

test("the published program has no test mode", async () => {
  for (const text of ["PLINTH_TEST_DIR", "PLINTH_TEST_RECORD", "PLINTH_TEST_SETTINGS", "Plinth (test)"]) {
    expect(holds(EXE, text), `the test build holds ${text}`).toBe(true);
    expect(holds(NORMAL_EXE, text), `the published program holds ${text}`).toBe(false);
  }

  // The test build is driven through a port, and it is seen here: what finds none below does find one.
  const plinth = await startPlinth({ template: TEMPLATE });
  try {
    await shot(plinth.page, "test-build");
    expect(await listeningPorts(await treeWithWebView(plinth.child.pid))).not.toEqual([]);
  } finally {
    await plinth.stop();
  }

  // The published one listens nowhere, and neither the variable nor a closed input means anything to it.
  const dir = newFolder("published");
  const normal = spawn(NORMAL_EXE, [], { env: environment({ PLINTH_TEST_DIR: dir }), stdio: "ignore" });
  try {
    await treeWithWebView(normal.pid);
    await pause(QUIET_MS);
    expect(await isRunning(normal.pid)).toBe(true);
    expect(await listeningPorts(await treeWithWebView(normal.pid))).toEqual([]);
    expect(readdirSync(dir)).toEqual([]);
  } finally {
    await kill(normal.pid);
    removeFolder(dir);
  }
});

/** Everything in `dir`: each path with its date and, for a file, its content; `null` without the folder. */
function contents(dir) {
  if (!existsSync(dir)) return null;
  return readdirSync(dir, { recursive: true })
    .sort()
    .map((name) => {
      const path = join(dir, name);
      const stat = statSync(path);
      const hash = stat.isFile() ? createHash("sha256").update(readFileSync(path)).digest("hex") : "folder";
      return `${name} ${stat.mtimeMs} ${hash}`;
    });
}

/** Starts the test build with `variables` and its input open, and waits for it to end by itself: its code and its stderr. */
async function runToItsEnd(variables) {
  const child = spawn(EXE, [], { env: environment(variables), stdio: ["pipe", "ignore", "pipe"] });
  let stderr = "";
  let ended = null;
  child.stderr.setEncoding("utf8").on("data", (text) => (stderr += text));
  // `close`, not `exit`: stderr has been read to its end.
  child.on("close", (code) => (ended = { code }));
  try {
    await expect.poll(() => ended, { timeout: 15_000, message: "it ends by itself" }).not.toBeNull();
    return { code: ended.code, stderr };
  } finally {
    if (ended === null) await kill(child.pid);
  }
}

test("a test build without its folder does not start", async () => {
  const users = join(process.env.APPDATA, "plinth");
  const before = contents(users);
  const dir = newFolder("refused");
  try {
    const missing = join(dir, "missing");
    for (const [variables, why] of [
      [{}, "PLINTH_TEST_DIR is not set"],
      [{ PLINTH_TEST_DIR: missing }, `PLINTH_TEST_DIR: \`${missing}\` does not exist`],
      [{ PLINTH_TEST_DIR: dir, PLINTH_TEST_RECORD: "record.txt" }, "PLINTH_TEST_RECORD: `record.txt` is not an absolute path"],
    ]) {
      const { code, stderr } = await runToItsEnd(variables);
      expect(stderr).toContain(why);
      expect(code, why).toBe(2);
    }
    expect(readdirSync(dir)).toEqual([]);
    expect(contents(users)).toEqual(before);
  } finally {
    removeFolder(dir);
  }
});

/**
 * Starts the program of its first argument on the data folder of its second,
 * says its pid and stays, holding its input open. `detached`, because Node
 * ends its ordinary children with itself on Windows, and then Plinth would
 * close whatever it did with its input. Its outputs go nowhere, so the input
 * is all that ties it to this process.
 */
const STARTER = `
  const { spawn } = require("node:child_process");
  const [, exe, dir] = process.argv;
  const plinth = spawn(exe, [], {
    detached: true,
    env: { ...process.env, PLINTH_TEST_DIR: dir },
    stdio: ["pipe", "ignore", "ignore"],
  });
  // As text: Playwright asks for colours, and a number would come with them.
  plinth.on("spawn", () => console.log(String(plinth.pid)));
  setInterval(() => {}, 1000);
`;

test("it closes when whoever started it dies", async () => {
  const dir = newFolder("orphan");
  const starter = spawn(process.execPath, ["-e", STARTER, EXE, dir], {
    env: environment(),
    stdio: ["ignore", "pipe", "inherit"],
  });
  let pid = null;
  createInterface({ input: starter.stdout }).once("line", (line) => (pid = Number(line)));
  try {
    await expect.poll(() => pid, { timeout: 15_000, message: "the starter says the pid" }).toBeGreaterThan(0);
    const tree = await treeWithWebView(pid);
    // While its starter lives it stays: it is not closing for another reason.
    await pause(QUIET_MS);
    expect(await isRunning(pid)).toBe(true);

    // Only the starter: `kill` would take Plinth, which is under it, too.
    starter.kill("SIGKILL");

    await expect
      .poll(async () => {
        const running = await Promise.all(tree.map((each) => isRunning(each)));
        return tree.filter((_, i) => running[i]);
      }, { ...PROCESS, message: "Plinth and its WebView2 have ended" })
      .toEqual([]);
  } finally {
    starter.kill("SIGKILL");
    if (pid !== null && (await isRunning(pid))) await kill(pid);
    removeFolder(dir);
  }
});
