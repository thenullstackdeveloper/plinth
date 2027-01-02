// Measures what a template costs on the display of the panel, with a Plinth of its own:
// `pnpm --dir ui measure --template <folder or .yaml>`. The user's Plinth stays open, and its
// settings are only read. The one measured keeps its data in a folder of this run, writes its keys
// and launchers down instead of sending them, and closes with this process, however it ends.
import { spawn } from "node:child_process";
import {
  cpSync,
  existsSync,
  mkdirSync,
  openSync,
  readdirSync,
  readFileSync,
  rmSync,
  statSync,
  writeFileSync,
} from "node:fs";
import { basename, dirname, join, resolve } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";

const here = dirname(fileURLToPath(import.meta.url));
const target = join(here, "..", "..", "target");

/** `cpuMs` of processor time in `wallMs`, in % of one core. */
export const corePercent = (cpuMs, wallMs) => Math.round((cpuMs / wallMs) * 1000) / 10;

/** The % of pixels that differ between two pictures of the same size, in BGRA bytes. */
export function changedPercent(before, after) {
  if (before.length === 0 || before.length % 4 !== 0 || before.length !== after.length) {
    throw new Error(`These are not two pictures of the same size: ${before.length} and ${after.length} bytes.`);
  }
  let changed = 0;
  for (let i = 0; i < before.length; i += 4) {
    if (before[i] !== after[i] || before[i + 1] !== after[i + 1] || before[i + 2] !== after[i + 2]) changed += 1;
  }
  return Math.round((changed / (before.length / 4)) * 1000) / 10;
}

const OPTIONS = ["template", "motion", "seconds", "display", "exe", "windows-off", "pictures", "out", "script"];
/** The options without a value: there or not. */
const SWITCHES = ["hidden"];

/** What the command line `argv` asks for, with its paths from `cwd`. Throws an error for the user. */
export function parseOptions(argv, { cwd }) {
  const given = {};
  const words = argv.filter((word, index) => !(word === "--" && argv.indexOf("--") === index));
  for (let i = 0; i < words.length; i += 1) {
    const name = words[i].replace(/^--/, "");
    if (words[i].startsWith("--") && SWITCHES.includes(name)) {
      given[name] = true;
      continue;
    }
    if (!words[i].startsWith("--") || !OPTIONS.includes(name)) throw new Error(`Unknown option: ${words[i]}`);
    i += 1;
    const value = words[i];
    if (value === undefined || value === "" || value.startsWith("--")) throw new Error(`--${name} needs a value.`);
    given[name] = value;
  }
  if (given.template === undefined) throw new Error("--template is missing: a template's folder or .yaml file.");
  const motion = given.motion ?? "always";
  if (!["always", "reduced"].includes(motion)) throw new Error(`--motion is always or reduced, not ${motion}.`);
  const pictures = given.pictures ?? "quality";
  if (!["quality", "balanced", "performance"].includes(pictures)) {
    throw new Error(`--pictures is quality, balanced or performance, not ${pictures}.`);
  }
  const seconds = given.seconds ?? "60";
  if (!/^\d+$/.test(seconds) || Number(seconds) < 1 || Number(seconds) > 3600) {
    throw new Error(`--seconds is a whole number from 1 to 3600, not ${seconds}.`);
  }
  const windowsOff = given["windows-off"] ?? "off";
  if (!["on", "off"].includes(windowsOff)) throw new Error(`--windows-off is on or off, not ${windowsOff}.`);
  return {
    template: resolve(cwd, given.template),
    motion,
    pictures,
    seconds: Number(seconds),
    display: given.display,
    exe: given.exe && resolve(cwd, given.exe),
    out: given.out && resolve(cwd, given.out),
    script: given.script && resolve(cwd, given.script),
    hidden: given.hidden ?? false,
    windowsOff: windowsOff === "on",
  };
}

/** The `prefs.json` of the Plinth measured: the user's panel, from their own `users`, on this template. */
export function preferences(users, { display, motion, pictures, template, windowsOff = false }) {
  return {
    sidebar_side: users?.sidebar_side ?? "right",
    last_template: template,
    monitor: display ?? users?.monitor ?? null,
    full_screen: users?.full_screen ?? display !== undefined,
    ...(users?.key_size && { key_size: users.key_size }),
    ...(users?.layout && { layout: users.layout }),
    motion,
    moving_pictures: pictures,
    // The guard moves the mouse of whoever is using the computer.
    keep_mouse_off: false,
    // Nor are their windows moved, unless what that costs is what is measured.
    keep_windows_off: windowsOff,
  };
}

/** What the Plinth measured is started with: `env`, its own folder and record, the `script` its page runs, if any, and no debugging port. */
export function environment(env, { dir, record, script }) {
  const { WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: _, PLINTH_TEST_SCRIPT: __, ...rest } = env;
  return { ...rest, PLINTH_TEST_DIR: dir, PLINTH_TEST_RECORD: record, ...(script && { PLINTH_TEST_SCRIPT: script }) };
}

/** Why Plinth did not open the template asked for, from what it wrote in its `log`, or `undefined`. */
export const refusal = (log) => /^plinth: (`.*` did not load: .*)$/m.exec(log)?.[1];

const sleep = (ms) => new Promise((done) => setTimeout(done, ms));

/** The user's saved settings, or `undefined` if there are none to read. */
function usersPreferences() {
  try {
    return JSON.parse(readFileSync(join(process.env.APPDATA, "plinth", "prefs.json"), "utf8"));
  } catch {
    return undefined;
  }
}

/** Runs `measure.ps1`, which looks from outside and touches nothing but to minimize a `hidden` panel, and gives what it saw. */
function look(pid, webview, seconds, out, { display, hidden }) {
  return new Promise((done, fail) => {
    const script = join(here, "measure.ps1");
    const args = ["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-File", script];
    const asked = [...(display ? [display] : []), ...(hidden ? ["-Hidden"] : [])];
    const child = spawn("powershell", [...args, pid, webview, seconds, out, ...asked], {
      stdio: ["ignore", "pipe", "inherit"],
      windowsHide: true,
    });
    let said = "";
    child.stdout.setEncoding("utf8").on("data", (text) => (said += text));
    child.once("error", fail);
    child.once("close", (code) => (code === 0 ? done(JSON.parse(said)) : fail(new Error("Plinth could not be measured."))));
  });
}

/**
 * Deletes the data that measures cut short left in `all`. None lasts two hours, so nobody is using
 * those. One that cannot be deleted stays: it is no reason not to measure.
 */
export function forgetOldData(all) {
  if (!existsSync(all)) return;
  for (const name of readdirSync(all).filter((each) => each.startsWith("measure-"))) {
    try {
      const old = Date.now() - statSync(join(all, name)).mtimeMs > 2 * 60 * 60 * 1000;
      if (old) rmSync(join(all, name, "data"), { recursive: true, force: true });
    } catch (error) {
      console.error(`${name} could not be cleaned: ${error.message}`);
    }
  }
}

async function measure(options) {
  const { template, motion, pictures, seconds, display, hidden, windowsOff } = options;
  const exe = options.exe ?? join(target, "release", "plinth-tauri.exe");
  if (!existsSync(exe)) {
    console.error(
      `There is no ${exe}. Build it first:\n` +
        "  pnpm --dir ui build\n" +
        "  cargo build --release -p plinth-tauri --features custom-protocol,test-mode",
    );
    return 2;
  }
  if (!existsSync(template)) {
    console.error(`There is no ${template}.`);
    return 2;
  }

  const out = options.out ?? join(target, "real-panel", `measure-${new Date().toISOString().replace(/[:.]/g, "-")}`);
  const data = join(out, "data");
  const name = basename(template);
  const isFolder = statSync(template).isDirectory();
  forgetOldData(join(target, "real-panel"));
  mkdirSync(join(data, "templates"), { recursive: true });
  cpSync(template, join(data, "templates", name), { recursive: true });
  const saved = preferences(usersPreferences(), {
    display,
    motion,
    pictures,
    template: isFolder ? `${name}/` : name,
    windowsOff,
  });
  writeFileSync(join(data, "prefs.json"), JSON.stringify(saved));
  const record = join(out, "record.txt");
  const log = join(out, "plinth.log");

  // `detached`: Node ends its ordinary children with itself, before Plinth can close as it should.
  const plinth = spawn(exe, [], {
    detached: true,
    env: environment(process.env, { dir: data, record, script: options.script }),
    // To a file, that outlives this process: WebView2 writes there as it closes.
    stdio: ["pipe", "ignore", openSync(log, "w")],
  });
  plinth.stdin.on("error", () => {}); // It ended first.
  const exited = new Promise((done, fail) => {
    plinth.once("exit", done);
    plinth.once("error", fail);
  });
  exited.catch(() => {});
  // Plinth opens its default template in place of one it refuses, and that is not what was asked.
  let watch;
  const refused = new Promise((_, fail) => {
    watch = setInterval(() => {
      const why = refusal(readFileSync(log, "utf8"));
      if (why) fail(new Error(why));
    }, 250);
  });
  refused.catch(() => {});
  try {
    const ended = exited.then((code) => {
      throw new Error(`Plinth ended with ${code} before it was measured.`);
    });
    const seen = await Promise.race([
      look(plinth.pid, join(data, "webview"), seconds, out, { display: saved.monitor, hidden }),
      ended,
      refused,
    ]);
    // A minimized panel has no picture to compare.
    const raw = hidden ? [] : [1, 2].map((index) => join(out, `${index}.bgra`));
    const result = {
      template: name,
      motion,
      moving_pictures: pictures,
      seconds,
      display: saved.monitor,
      hidden,
      windowsOff,
      cpu: corePercent(seen.cpuMs, seen.wallMs),
      counted: seen.counted,
      gpu: seen.gpu,
      changed: hidden ? null : changedPercent(...raw.map((path) => readFileSync(path))),
      size: { width: seen.width, height: seen.height },
      processes: seen.processes,
      pictures: hidden ? [] : ["1.png", "2.png"],
      keys: readFileSync(record, "utf8").split("\n").filter(Boolean).length,
    };
    raw.forEach((path) => rmSync(path));
    writeFileSync(join(out, "result.json"), `${JSON.stringify(result, null, 2)}\n`);
    console.table({
      [name]: {
        motion,
        "moving pictures": pictures,
        size: `${seen.width}×${seen.height}`,
        "CPU, % of a core": result.cpu,
        "GPU, %": result.gpu ?? "not read",
        "pixels that change, %": result.changed ?? "hidden",
      },
    });
    console.log(out);
    return 0;
  } catch (error) {
    const said = readFileSync(log, "utf8").trim();
    throw new Error(said && !said.includes(error.message) ? `${error.message}\n${said}` : error.message);
  } finally {
    clearInterval(watch);
    plinth.stdin.end();
    const inTime = await Promise.race([exited.then(() => true, () => true), sleep(5_000)]);
    if (!inTime) plinth.kill();
    rmSync(data, { recursive: true, force: true, maxRetries: 20, retryDelay: 250 });
  }
}

async function main() {
  let options;
  try {
    // pnpm runs this from `ui/`, and says where the user was.
    options = parseOptions(process.argv.slice(2), { cwd: process.env.INIT_CWD ?? process.cwd() });
  } catch (error) {
    console.error(error.message);
    return 2;
  }
  return measure(options);
}

if (process.argv[1] && import.meta.url === pathToFileURL(resolve(process.argv[1])).href) {
  main().then(
    (code) => process.exit(code),
    (error) => {
      console.error(error.message);
      process.exit(1);
    },
  );
}
