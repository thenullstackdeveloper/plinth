// Measures what the two radars of Night Shift cost beside the two texts that were in their place, on the
// display of the panel: the one Plinth brings and the one of `tests/fixtures/night-shift-text/`, in turns, so
// that what else the computer does is in both.
//
//   node ui/scripts/measure-radars.mjs
//
// It builds Plinth, which leaves the panel free, and then measures each one for a minute, in three times: some four
// minutes with the panel covered, which it says before it starts. Each time is one of `measure.mjs`, whose Plinth is
// another than the user's and keeps its data apart: theirs stays open and nothing of it changes, though its panel is under
// the other meanwhile. It ends with three lines, which it writes in `target/real-panel/radars.txt` too: what each one costs,
// and how much more the radars do, which is the median of what each one of them cost over the texts after it. If that
// is over a point in some turns and not in others, a fourth one tells it. Nothing else of it stays, however it ends (`sweeper`).
//
// `--exe` measures a test build that is there already, `--seconds` is how long each one is measured in all, `--times`, in
// how many times, and `--display`, where. `--alarm` has the radar of the memory in its alarm all the time, whose edge
// beats, with the moving pictures on Balanced, which slow all the rest.
import { spawn, spawnSync } from "node:child_process";
import { cpSync, existsSync, mkdirSync, mkdtempSync, readdirSync, readFileSync, rmSync, statSync, writeFileSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { setTimeout as pause } from "node:timers/promises";
import { fileURLToPath, pathToFileURL } from "node:url";

const here = dirname(fileURLToPath(import.meta.url));
const repo = join(here, "..", "..");
const target = join(repo, "target");
const NIGHT_SHIFT = join(repo, "crates/plinth-tauri/bundled-templates/desktop");
const TEXTS = join(repo, "crates/plinth-tauri/tests/fixtures/night-shift-text");
const WIDGET = "widgets/performance-meter/widget.yaml";
/** How this same file is asked to be the process of `sweeper`. */
const SWEEP = "--sweep";

/** What is measured and in which order: one of each, `times` times. */
export const turns = (times) => Array.from({ length: times }, () => ["radars", "texts"]).flat();

/** What each time takes besides what it measures: Plinth starts, settles and closes. */
const BESIDES_SECONDS = 20;

/** How long each of the times is measured, of the `seconds` there are for each template. */
export const eachTime = ({ seconds, times }) => Math.ceil(seconds / times);

/** How many minutes the panel is covered. */
export const minutes = (options) => Math.ceil((2 * options.times * (eachTime(options) + BESIDES_SECONDS)) / 60);

const tenths = (number) => Math.round(number * 10) / 10;

/** The one in the middle of `all`, or the middle of the two that are. */
export function median(all) {
  const sorted = [...all].sort((a, b) => a - b);
  const half = sorted.length / 2;
  return Number.isInteger(half) ? (sorted[half - 1] + sorted[half]) / 2 : sorted[Math.floor(half)];
}

/** How far apart are the least and the most of `all`. */
const spread = (all) => Math.max(...all) - Math.min(...all);

/**
 * What `radars` cost over `texts`, which were measured in turns: the median of the differences between each of the first and
 * the one that came after it, and the noise, which is how far apart two times of the same were. With one of each, nobody knows it.
 */
export function compare(radars, texts) {
  const more = tenths(median(radars.map((cost, index) => cost - texts[index])));
  return { more, noise: radars.length < 2 ? null : tenths(Math.max(spread(radars), spread(texts))) };
}

/** A figure with its sign, for what is a difference. */
const signed = (number) => `${number < 0 ? "−" : "+"}${Math.abs(number).toFixed(1)}`;

/** What they may cost at the most, in points of a core: what this is asked. */
const AT_MOST = 1;

/** Why the times in `all`, results of `measure.mjs`, cannot be told from each other, or `undefined`. */
export function apart(all) {
  const ways = (what) => [...new Set(all.map(what))];
  const sizes = ways(({ size }) => `${size.width} × ${size.height}`);
  if (sizes.length > 1) return `The panel was not always of the same size: ${sizes.join(", ")}.`;
  const counted = ways((one) => one.counted);
  if (counted.length > 1) return `The processor was not always counted in the same way: ${counted.join(", ")}.`;
  return undefined;
}

/**
 * The three lines: `radars` and `texts` are the results of `measure.mjs`, in the order they came. And one more if in
 * some turns it is over `AT_MOST` and in others it is not.
 */
export function summary(radars, texts) {
  const line = (name, all) => {
    const cpu = all.map((one) => one.cpu);
    const gpu = all.map((one) => one.gpu).filter((one) => one !== null);
    const card = gpu.length < all.length ? "not read" : `${median(gpu).toFixed(1)} %`;
    return `${name}: ${median(cpu).toFixed(1)} % of a core (${cpu.map((one) => one.toFixed(1)).join(", ")}); graphics card: ${card}`;
  };
  const of = (what) => compare(radars.map(what), texts.map(what));
  const [cpu, hasCard] = [of(({ cpu }) => cpu), [...radars, ...texts].every(({ gpu }) => gpu !== null)];
  const isOver = new Set(radars.map((one, turn) => tenths(one.cpu - texts[turn].cpu) > AT_MOST));
  const noise = ({ noise }) => (noise === null ? "with one of each, no noise to tell" : `noise ${noise.toFixed(1)}`);
  const card = hasCard ? of(({ gpu }) => gpu) : null;
  return [
    line("Radars", radars),
    line("Texts", texts),
    `The radars cost ${signed(cpu.more)} points of a core (${noise(cpu)})${card === null ? "" : `, and ${signed(card.more)} of the graphics card (${noise(card)})`}`,
    ...(isOver.size > 1 ? [`In some turns they cost over ${AT_MOST} point and in others they do not: it has to be measured for longer.`] : []),
  ];
}

/** Writes in the folder `to` Night Shift with its texts: what it was, with the pictures it still has. */
export function withTexts(to) {
  cpSync(join(NIGHT_SHIFT, "images"), join(to, "images"), { recursive: true });
  cpSync(TEXTS, to, { recursive: true });
}

/** Writes in the folder `to` Night Shift as Plinth brings it; with `isAlarm`, with limits that the memory of no computer is under. */
export function withRadars(to, isAlarm = false) {
  if (!existsSync(join(NIGHT_SHIFT, WIDGET))) throw new Error("Night Shift has no radars: there is nothing to measure.");
  cpSync(NIGHT_SHIFT, to, { recursive: true });
  if (!isAlarm) return;
  const file = join(to, WIDGET);
  const says = readFileSync(file, "utf8");
  if (/^settings:/m.test(says)) throw new Error(`${WIDGET} has limits of its own: these would be there twice.`);
  const limits = "settings: { cpu_warn: 10, cpu_alarm: 11, memory_warn: 10, memory_alarm: 11 }";
  writeFileSync(file, says.replace(/^(version: .*\n)/m, `$1${limits}\n`));
}

/** What the command line `argv` asks for, with its paths from `cwd`. Throws an error for the user. */
export function parseOptions(argv, { cwd }) {
  const options = { seconds: 60, times: 3, exe: undefined, display: undefined, alarm: false };
  const words = argv.filter((word) => word !== "--");
  while (words.length > 0) {
    const name = words.shift().replace(/^--/, "");
    if (name === "alarm") {
      options.alarm = true;
      continue;
    }
    if (!Object.hasOwn(options, name)) throw new Error(`Unknown option: ${name}`);
    const value = words.shift();
    if (value === undefined) throw new Error(`--${name} needs a value.`);
    if (name === "exe") options.exe = resolve(cwd, value);
    else if (name === "display") options.display = value;
    else if (/^[1-9]\d{0,2}$/.test(value)) options[name] = Number(value);
    else throw new Error(`--${name} is a whole number from 1 to 999, not ${value}.`);
  }
  return options;
}

/**
 * Who cleans after this, however it ends: another process, which waits for this one to be gone. Then it ends the measure that was
 * going on, if it was cut short, with which its Plinth closes, and deletes `folder`.
 */
export function sweeper(folder) {
  const child = spawn(process.execPath, [fileURLToPath(import.meta.url), SWEEP, folder], {
    // So that Ctrl+C is not for it too.
    detached: true,
    windowsHide: true,
    stdio: ["pipe", "ignore", "ignore"],
  });
  child.stdin.on("error", () => {});
  const ended = new Promise((done) => child.once("close", done));
  return {
    /** The measure `pid` goes on, or none does. */
    going: (pid = 0) => child.stdin.write(`${pid}\n`),
    /** Cleans now. */
    async done() {
      child.stdin.end();
      await ended;
    },
  };
}

/** Deletes from `root` what was left by one that ended together with its sweeper. None takes an hour, so nobody is using those. */
export function forgetOld(root) {
  for (const name of readdirSync(root).filter((each) => each.startsWith("radars-"))) {
    try {
      if (Date.now() - statSync(join(root, name)).mtimeMs > 60 * 60 * 1000) rmSync(join(root, name), { recursive: true, force: true });
    } catch (error) {
      console.error(`${name} could not be deleted: ${error.message}`);
    }
  }
}

/** What the process of `sweeper` does. */
async function sweep(folder) {
  let said = "";
  for await (const text of process.stdin.setEncoding("utf8")) said += text;
  const going = Number(said.trim().split("\n").at(-1));
  if (going > 0) {
    try {
      process.kill(going);
    } catch {
      // It ended first.
    }
  }
  // Its files are open until Plinth and its WebView2 have closed.
  for (let turn = 0; turn < 120 && existsSync(folder); turn += 1) {
    try {
      rmSync(folder, { recursive: true, force: true });
    } catch {
      await pause(500);
    }
  }
}

/** Why what was measured in `out` says nothing of the radars, or `undefined`. */
export function useless(result, log) {
  const why = /^plinth: (?:could not read `.*plugins`|the widget `.*` is not used).*$/m.exec(log)?.[0];
  if (why !== undefined) return `There were no radars to measure: ${why}`;
  if (result.changed === 0) return "Nothing moved on the panel: the display has to be on, and the session open.";
  return undefined;
}

/** One time of `measure.mjs` with the template in `folder`, which leaves all it has in `out`: its `result.json`. Throws what it said if it could not. */
async function measured(folder, out, options, exe, clean) {
  const { display, alarm } = options;
  const args = ["--template", folder, "--seconds", eachTime(options), "--exe", exe, "--out", out, "--pictures", alarm ? "balanced" : "quality"];
  const child = spawn(process.execPath, [join(here, "measure.mjs"), ...args.map(String), ...(display ? ["--display", display] : [])], {
    stdio: ["ignore", "ignore", "pipe"],
  });
  clean.going(child.pid);
  let wrong = "";
  child.stderr.setEncoding("utf8").on("data", (text) => (wrong += text));
  const code = await new Promise((done, fail) => {
    child.once("error", fail);
    child.once("close", done);
  });
  clean.going();
  if (code !== 0) throw new Error(wrong.trim() || `measure.mjs ended with ${code}.`);
  const result = JSON.parse(readFileSync(join(out, "result.json"), "utf8"));
  const why = useless(result, readFileSync(join(out, "plinth.log"), "utf8"));
  if (why !== undefined) throw new Error(why);
  return result;
}

/** Builds the interface and then the Plinth to be measured, and gives its path. */
function built() {
  for (const command of [
    "pnpm --dir ui install --frozen-lockfile",
    "pnpm --dir ui build",
    "cargo build --release -p plinth-tauri --features custom-protocol,test-mode",
  ]) {
    // pnpm is a script on Windows, which only a shell opens.
    const { status } = spawnSync(command, { cwd: repo, stdio: "inherit", shell: true });
    if (status !== 0) throw new Error(`This did not work: ${command}`);
  }
  return join(target, "release", "plinth-tauri.exe");
}

async function main(argv) {
  if (argv[0] === SWEEP) return sweep(argv[1]);
  const options = parseOptions(argv, { cwd: process.cwd() });
  if (process.platform !== "win32") throw new Error("Only Windows can measure it.");
  const covered = `The panel is covered for about ${minutes(options)} minutes, and does not answer meanwhile.`;
  if (options.exe === undefined) console.log(`First it builds Plinth, with the panel free. ${covered}`);
  const exe = options.exe ?? built();
  console.log(`${options.exe === undefined ? "Now it measures. " : ""}${covered} Ctrl+C stops it.`);
  const root = join(target, "real-panel");
  mkdirSync(root, { recursive: true });
  forgetOld(root);
  const folder = mkdtempSync(join(root, "radars-"));
  const clean = sweeper(folder);
  const from = Date.now();
  const passed = () => Math.round((Date.now() - from) / 1000);
  try {
    withRadars(join(folder, "radars"), options.alarm);
    withTexts(join(folder, "texts"));
    const results = { radars: [], texts: [] };
    for (const which of turns(options.times)) {
      const out = join(folder, `${which}-${results[which].length}`);
      const result = await measured(join(folder, which), out, options, exe, clean);
      results[which].push(result);
      console.log(`${which}: ${result.cpu} % of a core, ${passed()} s from the start`);
    }
    const why = apart([...results.radars, ...results.texts]);
    if (why !== undefined) throw new Error(why);
    const { width, height } = results.radars[0].size;
    const lines = summary(results.radars, results.texts);
    writeFileSync(join(root, options.alarm ? "alarm-of-radars.txt" : "radars.txt"), `${lines.join("\n")}\n`);
    console.log(`\nAt ${width} × ${height}, in ${passed()} s:\n${lines.join("\n")}`);
  } finally {
    await clean.done();
    if (existsSync(folder)) console.error(`This could not be deleted: ${folder}`);
  }
}

if (process.argv[1] && import.meta.url === pathToFileURL(resolve(process.argv[1])).href) {
  main(process.argv.slice(2)).catch((error) => {
    console.error(error.message);
    process.exitCode = 1;
  });
}
