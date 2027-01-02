// @vitest-environment node
import { spawnSync } from "node:child_process";
import { existsSync, mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { basename, dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

import { afterEach, beforeEach, describe, expect, it } from "vitest";

import { minutes, parseOptions, summary, TEMPLATES } from "./measure-templates.mjs";

const here = dirname(fileURLToPath(import.meta.url));
const SCRIPT = join(here, "measure-templates.mjs");
const NAMES = ["desktop", "contraband", "contraband-dev"];

// The measure itself only runs on Windows: `e2e/real/measure.real.mjs`. This is what can be checked without it.
describe("the command", () => {
  let cwd;
  beforeEach(() => {
    cwd = mkdtempSync(join(tmpdir(), "plinth-templates-"));
    for (const folder of ["mine", "other", "more/mine"]) {
      mkdirSync(join(cwd, folder), { recursive: true });
      writeFileSync(join(cwd, folder, "template.yaml"), 'schema_version: "1"\n');
    }
    mkdirSync(join(cwd, "empty"));
  });
  afterEach(() => rmSync(cwd, { recursive: true, force: true }));

  it("needs nothing to measure Night Shift and the two Contraband", () => {
    const options = parseOptions([], { cwd });
    expect(options).toMatchObject({ seconds: 60, times: 3, exe: undefined, display: undefined });
    expect(options.folders.map((folder) => basename(folder))).toEqual(NAMES);
    expect(options.folders.filter((folder) => !existsSync(join(folder, "template.yaml"))), "folders with no template").toEqual([]);
    expect(TEMPLATES).toHaveLength(NAMES.length);
  });

  it("measures the folders it is given, from where the user is", () => {
    const options = parseOptions(["--", "mine", "--seconds", "15", "other", "--times", "1", "--display", "x", "--exe", "plinth.exe"], { cwd });
    expect(options.folders).toEqual([join(cwd, "mine"), join(cwd, "other")]);
    expect(options).toMatchObject({ seconds: 15, times: 1, display: "x", exe: join(cwd, "plinth.exe") });
  });

  it.each([
    ["the alarm, which is of the radars", ["--alarm"], /alarm/],
    ["the paces, which are of the radars", ["--paces"], /paces/],
    ["what it does not know", ["--template", "mine"], /template/],
    ["an option with no value", ["--seconds"], /seconds/],
    ["no time at all", ["--seconds", "0"], /seconds/],
    ["times that are no number", ["--times", "two"], /times/],
    ["a folder with no template", ["mine", "empty"], /empty/],
    ["a folder that is not there", ["nowhere"], /nowhere/],
    ["two with the same name, which would be told as one", ["mine", "more/mine"], /mine/],
  ])("refuses %s", (_, argv, why) => {
    expect(() => parseOptions(argv, { cwd })).toThrow(why);
  });

  it.skipIf(process.platform === "win32")("says that only Windows can", () => {
    const { status, stderr } = spawnSync(process.execPath, [SCRIPT], { encoding: "utf8" });
    expect([status, stderr.trim()]).toEqual([1, "Only Windows can measure it."]);
  });

  it("takes some six minutes, and less with fewer templates", () => {
    // Each time is a third of the minute, and what Plinth takes to start and to close.
    expect(minutes(parseOptions([], { cwd }))).toBe(6);
    expect(minutes(parseOptions(["mine"], { cwd }))).toBe(2);
    expect(minutes(parseOptions(["--seconds", "180"], { cwd }))).toBe(12);
  });
});

describe("what each template costs", () => {
  const all = (cpu, gpu = []) => cpu.map((one, index) => ({ cpu: one, gpu: gpu[index] ?? null }));

  it("is told in a line each, in order, with the median, each time, the noise and the graphics card", () => {
    const lines = summary({ desktop: all([12.9, 13.4, 12.8], [3, 5, 4]), contraband: all([9, 30, 9.5]), "contraband-dev": all([8, 8, 8]) });
    expect(lines).toHaveLength(3);
    const told = [
      { name: "desktop", cpu: "12.9", each: "12.9, 13.4, 12.8", noise: "0.6", card: "4.0 %" },
      // One time in which the computer did something else does not change what it costs.
      { name: "contraband", cpu: "9.5", each: "9.0, 30.0, 9.5", noise: "21.0", card: "not read" },
      { name: "contraband-dev", cpu: "8.0", each: "8.0, 8.0, 8.0", noise: "0.0", card: "not read" },
    ];
    told.forEach(({ name, cpu, each, noise, card }, at) => {
      expect(lines[at]).toMatch(new RegExp(`^${name}: ${cpu.replace(".", "\\.")} % of a core\\b`));
      expect(lines[at]).toContain(each);
      expect(lines[at]).toContain(`noise ${noise}`);
      expect(lines[at]).toContain(`graphics card: ${card}`);
    });
  });

  it("has no noise to tell with one time alone", () => {
    const [line, ...more] = summary({ desktop: all([12.9]) });
    expect(more).toEqual([]);
    expect(line).toMatch(/^desktop: 12\.9 % of a core\b/);
    expect(line).not.toMatch(/noise \d/);
  });
});
