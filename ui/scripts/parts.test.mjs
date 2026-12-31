import { execFile } from "node:child_process";
import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { promisify } from "node:util";

import { describe, expect, it } from "vitest";

const UI = join(dirname(fileURLToPath(import.meta.url)), "..");

/** The tests that `part` of `config` runs, all of them without it. They are only listed: nothing is opened.
 * Without their lines, which several that read the files at once may take from what each has made of them. */
async function testsOf(config, part = "") {
  const { stdout } = await promisify(execFile)(process.execPath, ["node_modules/@playwright/test/cli.js", "test", "-c", config, "--list", "--reporter=list"], {
    cwd: UI,
    env: { ...process.env, PLINTH_PART: part, PLINTH_TAKES_OVER_THIS_PC: "1" },
    maxBuffer: 1 << 24,
  });
  return stdout.split("\n").filter((line) => line.startsWith("  [")).map((line) => line.trim().replace(/:\d+:\d+/, ""));
}

/** The parts a workflow runs at once: its only `part: [...]`. */
function partsOf(workflow) {
  const all = [...readFileSync(join(UI, "../.github/workflows", workflow), "utf8").matchAll(/^ +part: \[(.*)\]$/gm)];
  expect(all, workflow).toHaveLength(1);
  return all[0][1].split(", ");
}

describe.each([
  ["playwright.config.ts", "ci.yml"],
  ["playwright.real.config.mjs", "windows.yml"],
])("the parts of %s", (config, workflow) => {
  it("are all the tests, each once", { timeout: 60_000 }, async () => {
    const parts = partsOf(workflow);
    const [all, ...each] = await Promise.all([testsOf(config), ...parts.map((part) => testsOf(config, part))]);
    expect(all.length).toBeGreaterThan(50);
    expect(new Set(all).size, "each has a name of its own").toBe(all.length);
    each.forEach((tests, at) => expect(tests.length, `${parts[at]} has tests`).toBeGreaterThan(0));
    expect(each.flat().sort()).toEqual([...all].sort());
  });
});
