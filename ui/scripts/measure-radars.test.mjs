// @vitest-environment node
import { spawn, spawnSync } from "node:child_process";
import { existsSync, mkdirSync, mkdtempSync, readdirSync, readFileSync, rmSync, utimesSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";

import { afterEach, describe, expect, it } from "vitest";

import { apart, compare, eachTime, forgetOld, median, minutes, parseOptions, summary, turns, useless, withRadars, withTexts } from "./measure-radars.mjs";

const here = dirname(fileURLToPath(import.meta.url));
const tauri = join(here, "..", "..", "crates", "plinth-tauri");
const NIGHT_SHIFT = join(tauri, "bundled-templates", "desktop");
const TEXTS = join(tauri, "tests", "fixtures", "night-shift-text");

// The measure itself only runs on Windows: `e2e/real/measure.real.mjs`. This is what can be checked without it.
describe("what the radars cost", () => {
  it("is measured in turns", () => {
    expect(turns(3)).toEqual(["radars", "texts", "radars", "texts", "radars", "texts"]);
    // With several, none of them is always the first, nor after the same one each time the computer warms up.
    expect(turns(3, ["a", "b", "c", "d"])).toEqual(["a", "b", "c", "d", "b", "c", "d", "a", "c", "d", "a", "b"]);
  });

  it("is the median of the differences of each turn, with the noise there is between two times of the same", () => {
    expect(median([3, 1, 2])).toBe(2);
    expect(median([4, 1, 2, 3])).toBe(2.5);
    expect(compare([12.9, 13.4, 12.8], [12.4, 12.6, 12.5])).toEqual({ more: 0.5, noise: 0.6 });
    // One turn in which the computer did something else counts as one.
    expect(compare([12.9, 30, 12.8], [12.4, 12.6, 12.5]).more).toBe(0.5);
    expect(compare([12], [12.5])).toEqual({ more: -0.5, noise: null });
  });

  it("is told in three lines", () => {
    const all = (cpu, gpu = []) => cpu.map((one, index) => ({ cpu: one, gpu: gpu[index] ?? null }));
    expect(summary(all([12.9, 13.4, 12.8]), all([12.4, 12.6, 12.5]))).toEqual([
      "Radars: 12.9 % of a core (12.9, 13.4, 12.8); graphics card: not read",
      "Texts: 12.5 % of a core (12.4, 12.6, 12.5); graphics card: not read",
      "The radars cost +0.5 points of a core (noise 0.6)",
    ]);
    expect(summary(all([12, 12, 12], [3, 4, 5]), all([12.4, 12.6, 12.5], [3, 3, 3]))[2]).toBe(
      "The radars cost −0.5 points of a core (noise 0.2), and +1.0 of the graphics card (noise 2.0)",
    );
  });

  // What is asked of it is whether they cost a point more at the most.
  it("is not decided by turns that say one thing and the other", () => {
    const said = (radars, texts) => summary(...[radars, texts].map((all) => all.map((cpu) => ({ cpu, gpu: null })))).slice(2);
    const undecided = "In some turns they cost over 1 point and in others they do not: it has to be measured for longer.";
    expect(said([13, 15, 13], [12.5, 12.5, 12.5])).toEqual(["The radars cost +0.5 points of a core (noise 2.0)", undecided]);
    expect(said([13.6, 13.9, 13], [12.5, 12.5, 12.5])[1], "whatever the noise is").toBe(undecided);
    expect(said([39.2, 44.8, 34.8], [34.7, 29.5, 30.2]), "over it in all of them").toHaveLength(1);
    expect(said([12.9, 13.4, 12.8], [12.4, 12.6, 12.5]), "in none of them").toHaveLength(1);
    expect(said([13.5, 13.2], [12.5, 12.5]), "one point is not over it").toHaveLength(1);
    expect(said([20], [12]), "there is one alone").toHaveLength(1);
  });

  it("is told of each pace, over the same texts", () => {
    const all = (...cpu) => cpu.map((one) => ({ cpu: one, gpu: null }));
    const others = { ten: all(14, 15, 14.5), still: all(12.5, 12.6, 12.4) };
    expect(summary(all(17, 18, 17.5), all(12.5, 12.5, 12.5), others)).toEqual([
      "Radars: 17.5 % of a core (17.0, 18.0, 17.5); graphics card: not read",
      "Radars at 10: 14.5 % of a core (14.0, 15.0, 14.5); graphics card: not read",
      "Radars still: 12.5 % of a core (12.5, 12.6, 12.4); graphics card: not read",
      "Texts: 12.5 % of a core (12.5, 12.5, 12.5); graphics card: not read",
      "The radars cost +5.0 points of a core (noise 1.0)",
      "At 10 they cost +2.0 points of a core (noise 1.0)",
      "Still they cost +0.0 points of a core (noise 0.2)",
    ]);
    const undecided = summary(all(17, 17, 17), all(12.5, 12.5, 12.5), { ten: all(13, 14, 15) });
    expect(undecided.slice(3)).toEqual([
      "The radars cost +4.5 points of a core (noise 0.0)",
      "At 10 they cost +1.5 points of a core (noise 2.0)",
      "In some turns they cost over 1 point and in others they do not: it has to be measured for longer.",
    ]);
  });

  it("is of times that were measured in the same way", () => {
    const one = { size: { width: 1920, height: 480 }, counted: "cycles" };
    expect(apart([one, { ...one }])).toBeUndefined();
    expect(apart([one, { ...one, size: { width: 1920, height: 1080 } }])).toBe("The panel was not always of the same size: 1920 × 480, 1920 × 1080.");
    expect(apart([one, { ...one, counted: "time" }])).toBe("The processor was not always counted in the same way: cycles, time.");
  });
});

describe("the command", () => {
  const cwd = "/somewhere";

  it("needs nothing to measure what has to be measured", () => {
    expect(parseOptions([], { cwd })).toEqual({ seconds: 60, times: 3, exe: undefined, display: undefined, alarm: false, paces: false });
    expect(parseOptions(["--paces"], { cwd }).paces).toBe(true);
    expect(parseOptions(["--", "--seconds", "15", "--alarm", "--times", "1"], { cwd })).toMatchObject({ seconds: 15, times: 1, alarm: true });
  });

  it("refuses what it does not know", () => {
    for (const wrong of [["--template", "x"], ["--seconds"], ["--seconds", "0"], ["--times", "two"]]) {
      expect(() => parseOptions(wrong, { cwd }), wrong.join(" ")).toThrow();
    }
  });

  it.skipIf(process.platform === "win32")("says that only Windows can", () => {
    const { status, stderr } = spawnSync(process.execPath, [join(here, "measure-radars.mjs")], { encoding: "utf8" });
    expect([status, stderr.trim()]).toEqual([1, "Only Windows can measure it."]);
  });
});

describe("the two templates", () => {
  let folder;
  afterEach(() => rmSync(folder, { recursive: true, force: true }));
  const made = () => (folder = mkdtempSync(join(tmpdir(), "plinth-radars-")));
  const filesIn = (root) =>
    readdirSync(root, { recursive: true, withFileTypes: true })
      .filter((entry) => entry.isFile())
      .map((entry) => join(entry.parentPath, entry.name).slice(root.length + 1).replaceAll("\\", "/"))
      .sort();

  it("the one with the texts has all its pictures, and nothing of the widget", () => {
    const to = made();
    withTexts(to);
    const files = filesIn(to);
    expect(readFileSync(join(to, "template.yaml"), "utf8")).toBe(readFileSync(join(TEXTS, "template.yaml"), "utf8"));
    const asked = [...readFileSync(join(to, "template.yaml"), "utf8").matchAll(/"(images\/[^"]+)"/g)].map(([, path]) => path);
    expect(asked.length).toBeGreaterThan(20);
    expect(files).toEqual([...new Set(asked), "template.yaml"].sort());
  });

  it("the other is the one Plinth brings, and for the alarm only its limits are others", () => {
    const to = made();
    withRadars(join(to, "calm"));
    withRadars(join(to, "alarm"), true);
    expect(filesIn(join(to, "calm"))).toEqual(filesIn(NIGHT_SHIFT));
    const widget = "widgets/performance-meter/widget.yaml";
    for (const file of filesIn(NIGHT_SHIFT)) {
      const [was, calm, alarm] = [NIGHT_SHIFT, join(to, "calm"), join(to, "alarm")].map((root) => readFileSync(join(root, file)));
      expect(calm.equals(was), file).toBe(true);
      if (file !== widget) expect(alarm.equals(was), file).toBe(true);
    }
    const said = readFileSync(join(to, "alarm", widget), "utf8").split("\n");
    const limits = said.filter((line) => line.startsWith("settings:"));
    expect(limits).toHaveLength(1);
    expect(said.filter((line) => line !== limits[0]).join("\n")).toBe(readFileSync(join(NIGHT_SHIFT, widget), "utf8"));
    expect(existsSync(join(to, "texts"))).toBe(false);
  });
});

describe("how long it takes", () => {
  it("is some four minutes, of which each template has one", () => {
    const options = parseOptions([], { cwd: "/" });
    expect(eachTime(options) * options.times).toBe(60);
    expect(minutes(options)).toBe(4);
    expect(minutes({ ...options, paces: true }), "four of them and not two").toBe(8);
    // Never less than was asked for, and a whole number, which is what `measure.mjs` takes.
    expect(eachTime({ seconds: 10, times: 3 })).toBe(4);
  });
});

describe("a measure of something else", () => {
  it("is no measure of the radars", () => {
    const fine = { changed: 12.5 };
    expect(useless(fine, "plinth: something else\n")).toBeUndefined();
    expect(useless(fine, "plinth: could not read `C:\\x\\plugins`: not found\n")).toMatch(/no radars/);
    expect(useless(fine, "a line\nplinth: the widget `performance-meter` is not used: its brain is refused\n")).toMatch(/no radars/);
    expect(useless({ changed: 0 }, "")).toMatch(/Nothing moved/);
    // Where no picture was taken nobody knows.
    expect(useless({ changed: null }, "")).toBeUndefined();
  });
});

describe("what it leaves", () => {
  let root;
  let pids = [];
  const isRunning = (pid) => {
    try {
      process.kill(pid, 0);
      return true;
    } catch {
      return false;
    }
  };
  afterEach(() => {
    for (const pid of pids.filter(isRunning)) process.kill(pid, "SIGKILL");
    pids = [];
    rmSync(root, { recursive: true, force: true });
  });

  /** A process that measures as this does, with something that never ends in the place of `measure.mjs`, and then does `after`. */
  async function measuring(after = "") {
    root = mkdtempSync(join(tmpdir(), "plinth-sweep-"));
    const folder = join(root, "radars-x");
    const script = `
      import { spawn } from "node:child_process";
      import { mkdirSync, writeFileSync } from "node:fs";
      import { join } from "node:path";
      import { sweeper } from ${JSON.stringify(pathToFileURL(join(here, "measure-radars.mjs")).href)};
      const folder = ${JSON.stringify(folder)};
      mkdirSync(join(folder, "data"), { recursive: true });
      writeFileSync(join(folder, "data", "prefs.json"), "{}");
      const clean = sweeper(folder);
      const child = spawn(process.execPath, ["-e", "setInterval(() => {}, 1000)"], { stdio: "ignore" });
      clean.going(child.pid);
      process.stdout.write(child.pid + "\\n");
      ${after}
      setInterval(() => {}, 1000);
    `;
    const parent = spawn(process.execPath, ["--input-type=module", "-e", script], { stdio: ["ignore", "pipe", "inherit"] });
    const said = await new Promise((done) => parent.stdout.setEncoding("utf8").once("data", done));
    const child = Number(said);
    pids = [parent.pid, child];
    return { parent, child, folder };
  }

  it("is nothing when it is killed half way, and what was going on ends", async () => {
    const { parent, child, folder } = await measuring();
    expect([existsSync(folder), isRunning(child)]).toEqual([true, true]);
    parent.kill("SIGKILL");
    await expect.poll(() => [existsSync(folder), isRunning(child)], { timeout: 20_000 }).toEqual([false, false]);
    expect(existsSync(root), "nothing else is deleted").toBe(true);
  }, 30_000);

  it("is deleted by the next one if nobody could, and only that", () => {
    root = mkdtempSync(join(tmpdir(), "plinth-sweep-"));
    const old = new Date(Date.now() - 2 * 60 * 60 * 1000);
    for (const name of ["radars-old", "radars-now", "measure-old"]) {
      mkdirSync(join(root, name, "data"), { recursive: true });
      if (name.endsWith("old")) utimesSync(join(root, name), old, old);
    }
    writeFileSync(join(root, "radars.txt"), "the last one");
    utimesSync(join(root, "radars.txt"), old, old);
    forgetOld(root);
    expect(readdirSync(root).sort()).toEqual(["measure-old", "radars-now", "radars.txt"]);
  });

  it("is nothing when it ends by itself, and nobody is ended that was not going", async () => {
    // It stays open after it: on Windows what it started would end with it.
    const { child, folder, parent } = await measuring(`clean.going(); await clean.done(); process.stdout.write("clean");`);
    await new Promise((done) => parent.stdout.once("data", done));
    expect([existsSync(folder), isRunning(child)]).toEqual([false, true]);
  }, 30_000);
});
