import { execFile, spawn } from "node:child_process";
import { createHash } from "node:crypto";
import { cpSync, existsSync, mkdirSync, mkdtempSync, readdirSync, readFileSync, rmSync, statSync, writeFileSync } from "node:fs";
import { basename, dirname, join } from "node:path";
import { setTimeout as pause } from "node:timers/promises";
import { fileURLToPath } from "node:url";
import { promisify } from "node:util";

import { expect, test as base } from "@playwright/test";

import { centerOf, DATA_ROOT, EXE, NORMAL_EXE, startPlinth } from "./plinth.mjs";
import {
  click,
  cursor,
  foreground,
  isMinimized,
  isRunning,
  kill,
  notepadText,
  openNotepad,
  panelWindow,
  processTree,
} from "./windows.mjs";

const run = promisify(execFile);
const MEASURE = fileURLToPath(new URL("../../scripts/measure.mjs", import.meta.url));
const MEASURE_RADARS = fileURLToPath(new URL("../../scripts/measure-radars.mjs", import.meta.url));
const MEASURE_TEMPLATES = fileURLToPath(new URL("../../scripts/measure-templates.mjs", import.meta.url));
/** The reference template with glass over lights that move: about 8 % of a core. */
const GLASS = fileURLToPath(
  new URL("../../../crates/plinth-tauri/tests/reference/theme-cristal-motion", import.meta.url),
);
/** Its lights alone, at 15 frames a second. */
const LIGHTS = join(GLASS, "bokeh.webp");
/** The user's own Plinth data: these tests only read it. */
const USERS = join(process.env.APPDATA ?? "", "plinth");

/** How long to wait before saying that something did not happen. */
const QUIET_MS = 700;
/** The limit of what a press writes, which takes well under a second. */
const WRITTEN = { timeout: 5_000 };
/** The limit of what starts or ends a process. */
const PROCESS = { timeout: 30_000 };

/** A new folder for a test, in the folder of the real panel's data. */
function newFolder(name) {
  return mkdtempSync(join(DATA_ROOT, `${name}-`));
}

/** Deletes `dir`, waiting for WebView2 to let go of its files. */
function removeFolder(dir) {
  rmSync(dir, { recursive: true, force: true, maxRetries: 20, retryDelay: 250 });
}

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

/** This process's environment without what drives a test build, and with `variables`. */
function environment(variables = {}) {
  const env = { ...process.env, ...variables };
  for (const name of [
    "PLINTH_TEST_DIR",
    "PLINTH_TEST_RECORD",
    "PLINTH_TEST_SCRIPT",
    "PLINTH_TEST_SETTINGS",
    "WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS",
  ]) {
    delete env[name];
  }
  return env;
}

const isWebView = ({ name }) => /webview2/i.test(name);

/** The processes under `pid`, and itself, once `program` is among them with its whole WebView2 up. `check` throws if it is no use to wait. */
async function treeWithWebView(pid, program, check = () => {}) {
  let tree = [];
  await expect
    .poll(async () => {
      check();
      tree = await processTree(pid);
      const up = tree.some(({ name }) => name.toLowerCase() === basename(program).toLowerCase());
      return up ? tree.filter(isWebView).length : 0;
    }, { ...PROCESS, message: `${basename(program)} and its WebView2 are up: the browser, the GPU, the network and the page` })
    .toBeGreaterThanOrEqual(4);
  return tree;
}

/** The pid of every Notepad there is. */
async function notepads() {
  const { stdout } = await run("tasklist", ["/FI", "IMAGENAME eq notepad.exe", "/FO", "CSV", "/NH"], { windowsHide: true });
  return [...stdout.matchAll(/^"[^"]+","(\d+)"/gm)].map(([, pid]) => Number(pid)).sort((a, b) => a - b);
}

const test = base.extend({
  /** The published Plinth, open on the user's data as they leave it, and then a Notepad in front of the other windows. */
  // Playwright reads the first parameter: it has to be a pattern.
  desk: async ({}, use) => {
    // Something of the user's to leave as it is; a computer that has it keeps its own.
    const seeded = !existsSync(USERS);
    if (seeded) {
      mkdirSync(USERS, { recursive: true });
      writeFileSync(join(USERS, "prefs.json"), JSON.stringify({ sidebar_side: "left", last_template: null }));
      writeFileSync(join(USERS, "launchers.json"), JSON.stringify({ launchers: [{ name: "mine", target: "calc.exe" }] }));
    }
    const normal = spawn(NORMAL_EXE, [], { env: environment(), stdio: "ignore" });
    try {
      await treeWithWebView(normal.pid, NORMAL_EXE);
      const notepad = await openNotepad();
      try {
        // Whatever it writes as it starts is written before the test looks.
        await pause(QUIET_MS);
        await use({ normal, notepad });
      } finally {
        await kill(notepad.pid);
      }
    } finally {
      await kill(normal.pid);
      if (seeded) removeFolder(USERS);
    }
  },
});

test.describe.configure({ timeout: 180_000 });

/** A template whose buttons do everything that reaches another program. `keys.real.mjs` proves that keys like these arrive without a record. */
const RECORDED = `schema_version: "1.0"
metadata: { game: "Desktop", version: "record", author: "plinth" }
grid: { rows: 2, cols: 5 }
pages:
  - id: main
    components:
      - { id: key, position: { row: 0, col: 0 }, keys: "m", label: "Key" }
      - { id: chord, position: { row: 0, col: 1 }, keys: "shift+a", label: "Chord" }
      - { id: notes, position: { row: 0, col: 2 }, action: "app.launch:notes", label: "Notes" }
      - { id: hold, position: { row: 0, col: 3 }, hold: "w", label: "Hold" }
      - { id: loop, position: { row: 0, col: 4 }, loop: { keys: "f", every_ms: 200 }, label: "Loop" }
sidebar:
  default_side: right
  components:
    - { id: lock, position: { row: 0, col: 0 }, action: "app.toggle_lock", label: "Lock" }
`;

test("it writes to its record and nothing reaches the window in front", async () => {
  const dir = newFolder("recorded");
  const template = join(dir, "recorded");
  mkdirSync(template);
  writeFileSync(join(template, "template.yaml"), RECORDED);
  let plinth;
  let notepad;
  let before = null;
  try {
    plinth = await startPlinth({
      template,
      launchers: { launchers: [{ name: "notes", target: "notepad.exe" }] },
      record: true,
    });
    notepad = await openNotepad();
    before = await notepads();
    expect(before, "a Notepad that is open is seen").toContain(notepad.pid);
    const { page } = plinth;
    const press = async (name) => {
      const { x, y } = await centerOf(page, name);
      await click(x, y);
    };
    const written = (text) => expect.poll(() => plinth.recorded(), WRITTEN).toBe(text);
    const active = page.locator("button[data-active]");
    expect(await foreground()).toBe(notepad.hwnd);
    expect(await plinth.recorded()).toBe("");

    await press("Key");
    let lines = "key 50 down\nkey 50 up\n";
    await written(lines);
    await press("Chord");
    lines += "key 42 down\nkey 30 down\nkey 30 up\nkey 42 up\n";
    await written(lines);

    await press("Notes");
    lines += "open notes\n";
    await written(lines);
    // The time a Notepad takes to open, and more.
    await pause(3 * QUIET_MS);
    expect(await notepads(), "no other Notepad opened").toEqual(before);

    // The keyboard has the key up all along: read from it, the hold would be forgotten at once
    // and the second press would put the key down again.
    await press("Hold");
    lines += "key 17 down\n";
    await written(lines);
    await pause(QUIET_MS);
    await expect(active).toHaveText("Hold");
    await press("Hold");
    lines += "key 17 up\n";
    await written(lines);
    await expect(active).toHaveCount(0);

    // A loop sends from a thread of its own, and to the same record.
    await press("Loop");
    const round = "key 33 down\nkey 33 up\n";
    await expect.poll(() => plinth.recorded(), WRITTEN).toContain(lines + round.repeat(3));
    await press("Loop");
    await expect(active).toHaveCount(0);
    const all = await plinth.recorded();
    const rounds = Math.floor((all.length - lines.length) / round.length);
    expect(all).toBe(lines + round.repeat(rounds));
    await pause(QUIET_MS);
    expect(await plinth.recorded(), "the loop has stopped").toBe(all);

    expect(await notepadText(notepad.hwnd)).toBe("");
    expect(await foreground()).toBe(notepad.hwnd);
  } finally {
    // The ones a launch opened, if it did.
    if (before !== null) {
      for (const pid of await notepads()) if (!before.includes(pid)) await kill(pid);
    }
    if (notepad) await kill(notepad.pid);
    await plinth?.stop();
    removeFolder(dir);
  }
});

/** A button that shows nothing that changes, over `background` if there is one. */
const quiet = (background = "") => `schema_version: "1.0"
metadata: { game: "Desktop", version: "measured", author: "plinth" }
${background}grid: { rows: 2, cols: 5 }
pages:
  - id: main
    components:
      - { id: key, position: { row: 0, col: 2 }, keys: "m", label: "Key" }
sidebar:
  default_side: right
  components:
    - { id: lock, position: { row: 0, col: 0 }, action: "app.toggle_lock", label: "Lock" }
`;

/** A folder with the template `moving`, a folder with its lights, and `still.yaml`, a file. */
function templates() {
  const dir = newFolder("templates");
  mkdirSync(join(dir, "moving"));
  writeFileSync(join(dir, "moving", "template.yaml"), quiet('panel_background: { image: "bokeh.webp" }\n'));
  cpSync(LIGHTS, join(dir, "moving", "bokeh.webp"));
  writeFileSync(join(dir, "still.yaml"), quiet());
  return dir;
}

/** What is in the folder of the real panel's data, to know what a measure adds. */
const made = () => readdirSync(DATA_ROOT);

/** Starts `measure` with `args`, their paths written from the folder `from`, as `pnpm --dir ui measure` does. */
function startMeasure(from, args) {
  const child = spawn(process.execPath, [MEASURE, "--", ...args, "--exe", EXE], {
    // pnpm runs a script in `ui`, and says in INIT_CWD where the user is.
    cwd: dirname(dirname(MEASURE)),
    env: environment({ INIT_CWD: from }),
    stdio: ["ignore", "pipe", "pipe"],
  });
  const measure = { pid: child.pid, child, stdout: "", stderr: "", ended: null };
  child.stdout.setEncoding("utf8").on("data", (text) => (measure.stdout += text));
  child.stderr.setEncoding("utf8").on("data", (text) => (measure.stderr += text));
  child.on("close", (code) => (measure.ended = { code }));
  return measure;
}

/** The processes of `measure` while it measures. */
const treeOf = (measure) =>
  treeWithWebView(measure.pid, EXE, () => {
    if (measure.ended) throw new Error(`measure ended with ${measure.ended.code}: ${measure.stderr}`);
  });

/** Waits for `measure`, started when `before` was all there was, to end well: its `result.json` and `names`, all the pictures it left. */
async function resultOf(measure, before, names = ["1.png", "2.png"]) {
  await expect.poll(() => measure.ended, { timeout: 90_000, message: "measure ends by itself" }).not.toBeNull();
  expect(measure.ended.code, measure.stderr).toBe(0);
  const folders = made().filter((name) => name.startsWith("measure-") && !before.includes(name));
  expect(folders).toHaveLength(1);
  const folder = join(DATA_ROOT, folders[0]);
  const result = JSON.parse(readFileSync(join(folder, "result.json"), "utf8"));
  expect(result.pictures).toEqual(names);
  expect(readdirSync(folder).filter((name) => /\.(png|bgra)$/i.test(name)).sort()).toEqual(names);
  return { result, pictures: result.pictures.map((name) => readFileSync(join(folder, name))) };
}

/** The size a PNG says it has, in its first chunk. */
function sizeOf(png) {
  expect(png.subarray(1, 4).toString("latin1")).toBe("PNG");
  return { width: png.readUInt32BE(16), height: png.readUInt32BE(20) };
}

/** The processes of `tree` that have not ended. */
const left = (tree) => tree.filter(({ pid }) => isRunning(pid));

/** Ends `measure` and what it opened, passed or not, and deletes what it wrote since `before`. */
async function cleanUp(measure, tree, before) {
  if (isRunning(measure.pid)) await kill(measure.pid);
  for (const { pid } of left(tree)) await kill(pid);
  for (const name of made()) if (!before.includes(name)) removeFolder(join(DATA_ROOT, name));
}

test("two Plinths live side by side", async ({ desk: { normal, notepad } }) => {
  const before = made();
  const users = contents(USERS);
  const front = await foreground();
  const mouse = await cursor();
  expect(front).toBe(notepad.hwnd);

  // Windows counts the processor in steps of 15.6 ms: in 5 seconds, a template that costs little
  // can add up to none.
  const measure = startMeasure(dirname(GLASS), ["--template", basename(GLASS), "--seconds", "5"]);
  let tree = [];
  try {
    tree = await treeOf(measure);
    // While it measures, not only once it is gone.
    expect(await foreground()).toBe(front);
    expect(await cursor()).toBe(mouse);
    expect(isRunning(normal.pid)).toBe(true);

    const { result, pictures } = await resultOf(measure, before);

    expect(result).toMatchObject({ motion: "always", seconds: 5, hidden: false, keys: 0 });
    expect(result.template).toContain(basename(GLASS));
    expect(result.display ?? null).toBeNull();
    // Lights that move cost something, and are not the same 700 ms later.
    expect(result.cpu, JSON.stringify(result)).toBeGreaterThan(0);
    expect(result.changed, JSON.stringify(result)).toBeGreaterThan(0);
    expect(result.changed).toBeLessThanOrEqual(100);
    // GitHub's Windows has no graphics card, so it may have nothing to say of it.
    if (result.gpu !== null) expect(result.gpu).toBeGreaterThanOrEqual(0);
    expect(pictures.map(sizeOf)).toEqual([result.size, result.size]);
    // The user's prefs choose where it goes; those of a computer without any, the 900×300 window.
    if (JSON.parse(readFileSync(join(USERS, "prefs.json"), "utf8")).monitor == null) {
      expect(result.size.width / result.size.height).toBeCloseTo(3, 1);
    }
    // Its own WebView2 and not the other Plinth's, which has about as many processes.
    expect(result.processes).toBeGreaterThanOrEqual(4);
    expect(result.processes).toBeLessThan(1.5 * (await processTree(normal.pid)).length);
    expect(measure.stdout, "the table has the figure").toContain(String(result.cpu));

    await expect.poll(() => left(tree), { ...PROCESS, message: "the measured Plinth has ended" }).toEqual([]);
    expect(isRunning(normal.pid)).toBe(true);
    expect((await processTree(normal.pid)).filter(isWebView).length).toBeGreaterThanOrEqual(4);
    expect(contents(USERS)).toEqual(users);
    expect(await foreground()).toBe(front);
    expect(await cursor()).toBe(mouse);
    expect(await notepadText(notepad.hwnd)).toBe("");
  } finally {
    await cleanUp(measure, tree, before);
  }
});

test("a panel that does not move does not change", async () => {
  const from = templates();
  try {
    // The same lights with less motion, and a template of a single file.
    for (const [template, motion] of [
      ["moving", "reduced"],
      ["still.yaml", "always"],
    ]) {
      const before = made();
      const measure = startMeasure(from, ["--template", template, "--motion", motion, "--seconds", "1"]);
      try {
        const { result } = await resultOf(measure, before);
        expect(result, template).toMatchObject({ motion, seconds: 1, changed: 0 });
        expect(result.template).toContain(template);
      } finally {
        await cleanUp(measure, [], before);
      }
    }
  } finally {
    removeFolder(from);
  }
});

test("a hidden panel is measured without a picture", async () => {
  const from = templates();
  const before = made();
  const notepad = await openNotepad();
  let measure;
  let tree = [];
  try {
    const mouse = await cursor();
    measure = startMeasure(from, ["--hidden", "--template", "moving", "--seconds", "5"]);
    tree = await treeOf(measure);
    const plinth = tree.find(({ name }) => name.toLowerCase() === basename(EXE).toLowerCase());
    const hidden = async () => {
      if (measure.ended) throw new Error(`measure ended with ${measure.ended.code}: ${measure.stderr}`);
      // It may have no window yet.
      const panel = await panelWindow(plinth.pid).catch(() => null);
      return panel !== null && (await isMinimized(panel));
    };
    await expect.poll(hidden, { ...PROCESS, message: "the panel is minimized to be measured" }).toBe(true);
    expect(await foreground()).toBe(notepad.hwnd);
    expect(await cursor()).toBe(mouse);

    const { result } = await resultOf(measure, before, []);

    expect(result).toMatchObject({ motion: "always", seconds: 5, hidden: true, changed: null, keys: 0 });
    // The panel's before it was minimized: the 900×300 window, unless the user's prefs say another thing.
    if (!existsSync(join(USERS, "prefs.json"))) expect(result.size).toEqual({ width: 900, height: 300 });
    expect(result.cpu, JSON.stringify(result)).toBeGreaterThanOrEqual(0);
    expect(result.processes).toBeGreaterThanOrEqual(4);
    expect(measure.stdout, "the table says it").toMatch(/hidden/i);
    expect(await foreground()).toBe(notepad.hwnd);
    expect(await cursor()).toBe(mouse);
  } finally {
    if (measure) await cleanUp(measure, tree, before);
    await kill(notepad.pid);
    removeFolder(from);
  }
});

test("it measures what was asked for, or nothing", async () => {
  const from = templates();
  writeFileSync(join(from, "wide.yaml"), quiet().replace("{ row: 0, col: 2 }", "{ row: 0, col: 19 }").replace("cols: 5", "cols: 20"));
  try {
    for (const [args, why] of [
      [["--template", "wide.yaml"], /`wide` did not load: .*page grid width/],
      [["--template", "still.yaml", "--display", "\\\\.\\DISPLAY99"], /DISPLAY99 is not connected/],
    ]) {
      const before = made();
      const measure = startMeasure(from, [...args, "--seconds", "1"]);
      try {
        await expect.poll(() => measure.ended, { timeout: 60_000, message: "measure ends by itself" }).not.toBeNull();
        expect(measure.stderr).toMatch(why);
        expect(measure.ended.code).toBe(1);
        const folder = made().find((name) => name.startsWith("measure-") && !before.includes(name));
        expect(existsSync(join(DATA_ROOT, folder, "result.json"))).toBe(false);
      } finally {
        await cleanUp(measure, [], before);
      }
    }
  } finally {
    removeFolder(from);
  }
});

test("cut short, it leaves nothing behind", async ({ desk: { normal } }) => {
  const from = templates();
  const before = made();
  // Far longer than the wait below: what ends it is not that it was done.
  const measure = startMeasure(from, ["--template", "moving", "--seconds", "600"]);
  let tree = [];
  try {
    tree = await treeOf(measure);
    await pause(QUIET_MS);
    expect(left(tree).filter(isWebView).length, "it is measuring").toBeGreaterThanOrEqual(4);
    expect(measure.ended).toBeNull();

    // Only the command: `kill` would take everything under it, too.
    process.kill(measure.pid, "SIGKILL");

    await expect
      .poll(() => left(tree), { ...PROCESS, message: "the measured Plinth and its WebView2 have ended" })
      .toEqual([]);
    expect(isRunning(normal.pid)).toBe(true);
    expect((await processTree(normal.pid)).filter(isWebView).length).toBeGreaterThanOrEqual(4);
  } finally {
    await cleanUp(measure, tree, before);
    removeFolder(from);
  }
});

/**
 * What the two radars of Night Shift cost beside the two texts there were, in turns. This computer has no graphics card and is not
 * the one of anybody, so there is no limit: it is told, and it only fails if it cannot be measured. Each time takes
 * some twenty seconds more than it measures.
 */
for (const { name, args, times, paces = false } of [
  { name: "what the radars of Night Shift cost is told", args: [], times: 3 },
  // The edge of a key in its alarm beats all the time, also with Balanced, which slows the rest.
  { name: "what the radars cost in their alarm with Balanced is told", args: ["--alarm", "--times", "1"], times: 1 },
  { name: "what the radars would cost at another pace is told", args: ["--paces", "--times", "1", "--seconds", "5"], times: 1, paces: true },
]) {
  test(name, async () => {
    test.setTimeout((paces ? 4 : 2) * times * 90_000);
    const before = made();
    const users = contents(USERS);
    const from = Date.now();
    const child = spawn(process.execPath, [MEASURE_RADARS, "--seconds", "15", "--exe", EXE, ...args], { env: environment(), stdio: ["ignore", "pipe", "pipe"] });
    const measure = { pid: child.pid };
    let [said, wrong] = ["", ""];
    child.stdout.setEncoding("utf8").on("data", (text) => (said += text));
    child.stderr.setEncoding("utf8").on("data", (text) => (wrong += text));
    const ended = new Promise((done) => child.once("close", done));
    try {
      expect(await ended, wrong).toBe(0);
      const all = said.trim().split(/\r?\n/);
      // There may be one line more, which says that the turns do not agree.
      const lines = all.slice(all.findIndex((line) => line.startsWith("Radars:")));
      console.log(`${lines.join("\n")}\nIt took ${Math.round((Date.now() - from) / 1000)} s.`);
      const number = String.raw`\d+\.\d`;
      const each = Array(times).fill(number).join(", ");
      expect(lines[0]).toMatch(new RegExp(`^Radars: ${number} % of a core \\(${each}\\)`));
      if (paces) {
        expect(lines[1]).toMatch(new RegExp(`^Radars at 10: ${number} % of a core`));
        expect(lines[2]).toMatch(new RegExp(`^Radars still: ${number} % of a core`));
      }
      const rest = lines.slice(paces ? 3 : 1);
      expect(rest[0]).toMatch(new RegExp(`^Texts: ${number} % of a core \\(${each}\\)`));
      const cost = rest.slice(1).filter((line) => !line.startsWith("In some turns"));
      const say = ["The radars cost", ...(paces ? ["At 10 they cost", "Still they cost"] : [])];
      expect(cost).toEqual(say.map((words) => expect.stringMatching(new RegExp(`^${words} [+−]${number} points of a core`))));
      // Its own folders, and nothing of the user's.
      expect(made().filter((each) => each.startsWith("radars-") && !before.includes(each))).toEqual([]);
      expect(contents(USERS)).toEqual(users);
    } finally {
      await cleanUp(measure, [], before.concat("radars.txt", "alarm-of-radars.txt", "paces-of-radars.txt"));
    }
  });
}

test("the measure of the radars, cut short, leaves nothing behind", async () => {
  test.setTimeout(150_000);
  const before = made();
  const child = spawn(process.execPath, [MEASURE_RADARS, "--seconds", "60", "--times", "1", "--exe", EXE], { env: environment(), stdio: "ignore" });
  const measure = { pid: child.pid };
  let tree = [];
  try {
    tree = await treeWithWebView(child.pid, EXE);
    expect(made().filter((name) => !before.includes(name))).toEqual([expect.stringMatching(/^radars-/)]);
    // It alone, and not what it opened: who cleans after it is one of those.
    child.kill();
    await expect.poll(() => made().filter((name) => !before.includes(name)), { timeout: 90_000 }).toEqual([]);
    await expect.poll(() => left(tree).filter(({ name }) => /plinth|webview2/i.test(name)), PROCESS).toEqual([]);
  } finally {
    await cleanUp(measure, tree, before);
  }
});

/** What Night Shift and the two Contraband cost, once each and for a short time: here it is only told, as for the radars. */
test("what the three templates with a city or a cabin that moves cost is told, and nothing is left behind", async () => {
  test.setTimeout(3 * 90_000);
  const before = made();
  const users = contents(USERS);
  const from = Date.now();
  const child = spawn(process.execPath, [MEASURE_TEMPLATES, "--seconds", "15", "--times", "1", "--exe", EXE], { env: environment(), stdio: ["ignore", "pipe", "pipe"] });
  const measure = { pid: child.pid };
  let [said, wrong] = ["", ""];
  child.stdout.setEncoding("utf8").on("data", (text) => (said += text));
  child.stderr.setEncoding("utf8").on("data", (text) => (wrong += text));
  const ended = new Promise((done) => child.once("close", done));
  try {
    expect(await ended, wrong).toBe(0);
    // The last three: it says more while it measures.
    const lines = said.trim().split(/\r?\n/).slice(-3);
    console.log(`${lines.join("\n")}\nIt took ${Math.round((Date.now() - from) / 1000)} s.`);
    expect(lines).toEqual(
      ["desktop", "contraband", "contraband-dev"].map((name) => expect.stringMatching(new RegExp(String.raw`^${name}: \d+\.\d % of a core\b.*graphics card: `))),
    );
    expect(readFileSync(join(DATA_ROOT, "templates.txt"), "utf8").trim().split(/\r?\n/)).toEqual(lines);
    // Its own folders are gone, and nothing of the user's changed.
    expect(made().filter((name) => !before.includes(name) && name !== "templates.txt")).toEqual([]);
    expect(contents(USERS)).toEqual(users);
  } finally {
    await cleanUp(measure, [], before.concat("templates.txt"));
  }
});
