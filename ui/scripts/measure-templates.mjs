// Measures what several templates cost on the display of the panel, in turns, so that what else the computer does is in
// all of them: Night Shift, Contraband and Contraband for developers, or the ones it is given.
//
//   node ui/scripts/measure-templates.mjs [folder…]
//
// It builds Plinth, which leaves the panel free, and then measures each one for a minute, in three times, with the panel
// covered: it says for how long before it starts. Each time is one of `measure.mjs`, as in `measure-radars.mjs`, which has how
// it cleans after itself. It ends with a line for each template, which it writes in `target/real-panel/templates.txt` too: the
// median of what its times cost, each of them and the noise, which is how far apart they are.
//
// `--exe` measures a test build that is there already, `--seconds` is how long each one is measured in all, `--times`, in
// how many times, and `--display`, where.
import { existsSync, mkdirSync, mkdtempSync, writeFileSync } from "node:fs";
import { basename, dirname, join, resolve } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";

import { apart, BESIDES_SECONDS, built, eachTime, forgetOld, measured, median, parseOptions as parseMeasure, spread, sweeper, turns } from "./measure-radars.mjs";

const repo = join(dirname(fileURLToPath(import.meta.url)), "..", "..");
const TAURI = join(repo, "crates", "plinth-tauri");
/** The ones that are measured when none is said. Night Shift is the one to compare with. */
export const TEMPLATES = [join(TAURI, "bundled-templates", "desktop"), join(TAURI, "bundled-templates", "contraband"), join(TAURI, "tests", "reference", "contraband-dev")];

/** What the command line `argv` asks for, with its paths from `cwd`: that of `measure-radars.mjs`, and folders. Throws an error for the user. */
export function parseOptions(argv, { cwd }) {
  const words = argv.filter((word) => word !== "--");
  const folders = [];
  const rest = [];
  while (words.length > 0) {
    const word = words.shift();
    if (!word.startsWith("--")) folders.push(resolve(cwd, word));
    else if (["--alarm", "--paces"].includes(word)) throw new Error(`Unknown option: ${word.slice(2)}`);
    else rest.push(word, ...words.splice(0, 1));
  }
  const missing = folders.filter((folder) => !existsSync(join(folder, "template.yaml")));
  if (missing.length > 0) throw new Error(`There is no template in ${missing.join(", ")}.`);
  const all = folders.length > 0 ? folders : TEMPLATES;
  const names = all.map((folder) => basename(folder));
  if (new Set(names).size < names.length) throw new Error(`Two of the folders have the same name: ${names.join(", ")}.`);
  return { ...parseMeasure(rest, { cwd }), folders: all };
}

/** How many minutes the panel is covered. */
export const minutes = (options) => Math.ceil((options.folders.length * options.times * (eachTime(options) + BESIDES_SECONDS)) / 60);

/** A line for each template of `results`, by its name: the results of `measure.mjs`, in the order they came. */
export function summary(results) {
  return Object.entries(results).map(([name, all]) => {
    const cpu = all.map((one) => one.cpu);
    const gpu = all.map((one) => one.gpu).filter((one) => one !== null);
    const noise = all.length < 2 ? "one time alone, no noise to tell" : `noise ${spread(cpu).toFixed(1)}`;
    const card = gpu.length < all.length ? "not read" : `${median(gpu).toFixed(1)} %`;
    return `${name}: ${median(cpu).toFixed(1)} % of a core (${cpu.map((one) => one.toFixed(1)).join(", ")}; ${noise}); graphics card: ${card}`;
  });
}

async function main(argv) {
  const options = parseOptions(argv, { cwd: process.cwd() });
  if (process.platform !== "win32") throw new Error("Only Windows can measure it.");
  const covered = `The panel is covered for about ${minutes(options)} minutes, and does not answer meanwhile.`;
  if (options.exe === undefined) console.log(`First it builds Plinth, with the panel free. ${covered}`);
  const exe = options.exe ?? built();
  console.log(`${options.exe === undefined ? "Now it measures. " : ""}${covered} Ctrl+C stops it.`);
  const root = join(repo, "target", "real-panel");
  mkdirSync(root, { recursive: true });
  forgetOld(root);
  // Named as those of the radars, for an old one to be forgotten too.
  const folder = mkdtempSync(join(root, "radars-templates-"));
  const clean = sweeper(folder);
  const from = Date.now();
  const passed = () => Math.round((Date.now() - from) / 1000);
  try {
    const byName = Object.fromEntries(options.folders.map((each) => [basename(each), each]));
    const results = Object.fromEntries(Object.keys(byName).map((name) => [name, []]));
    for (const name of turns(options.times, Object.keys(byName))) {
      const result = await measured(byName[name], join(folder, `${name}-${results[name].length}`), options, exe, clean);
      results[name].push(result);
      console.log(`${name}: ${result.cpu} % of a core, ${passed()} s from the start`);
    }
    const all = Object.values(results).flat();
    const why = apart(all);
    if (why !== undefined) throw new Error(why);
    const lines = summary(results);
    writeFileSync(join(root, "templates.txt"), `${lines.join("\n")}\n`);
    const { width, height } = all[0].size;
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
