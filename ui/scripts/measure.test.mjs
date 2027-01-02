// @vitest-environment node
import { spawnSync } from "node:child_process";
import { existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, utimesSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";

import { afterEach, describe, expect, it } from "vitest";

import { changedPercent, corePercent, environment, forgetOldData, parseOptions, preferences, refusal } from "./measure.mjs";

const here = dirname(fileURLToPath(import.meta.url));
const SCRIPT = join(here, "measure.mjs");
const REFERENCE = join(here, "..", "..", "crates", "plinth-tauri", "tests", "reference");

describe("the share of a core", () => {
  it("is 100 for one core busy all the time", () => {
    expect(corePercent(60_000, 60_000)).toBe(100);
    expect(corePercent(0, 60_000)).toBe(0);
    // Several processes can fill more than one.
    expect(corePercent(12_500, 5_000)).toBe(250);
  });

  it("has one decimal", () => {
    expect(corePercent(500, 60_000)).toBe(0.8);
    expect(corePercent(4_860, 60_000)).toBe(8.1);
    expect(corePercent(1_000, 3_000)).toBe(33.3);
  });
});

describe("the share of pixels that changed", () => {
  /** A picture of `count` pixels, all of the same blue, green, red and alpha. */
  const picture = (count) => Buffer.alloc(count * 4, Buffer.from([10, 20, 30, 255]));

  /** `picture(count)` with the bytes at `places` one unit away from it. */
  const changedAt = (count, places) => {
    const pixels = picture(count);
    for (const place of places) pixels[place] += place % 4 === 3 ? -1 : 1;
    return pixels;
  };

  it("is 0 for two equal pictures and 100 for two with no pixel in common", () => {
    expect(changedPercent(picture(8), picture(8))).toBe(0);
    expect(changedPercent(picture(8), Buffer.alloc(8 * 4, 200))).toBe(100);
  });

  it("counts a pixel once, whichever of its colours changed", () => {
    // One pixel of four: its blue, its green, its red, and the three.
    for (const places of [[4], [5], [6], [4, 5, 6]]) {
      expect(changedPercent(picture(4), changedAt(4, places)), `bytes ${places}`).toBe(25);
    }
    // The last pixel counts as the first.
    expect(changedPercent(picture(4), changedAt(4, [0, 14]))).toBe(50);
  });

  it("does not look at the alpha, which a capture leaves with any value", () => {
    expect(changedPercent(picture(4), changedAt(4, [3, 7, 11, 15]))).toBe(0);
  });

  it("has one decimal", () => {
    expect(changedPercent(picture(3), changedAt(3, [0]))).toBe(33.3);
    expect(changedPercent(picture(1_000), changedAt(1_000, [2]))).toBe(0.1);
  });

  it("refuses pictures that cannot be compared", () => {
    expect(() => changedPercent(picture(4), picture(5))).toThrow();
    expect(() => changedPercent(picture(5), picture(4))).toThrow();
    // Two captures of nothing are a failed measure, not a still panel.
    expect(() => changedPercent(Buffer.alloc(0), Buffer.alloc(0))).toThrow();
  });
});

describe("the options", () => {
  const cwd = resolve("/somewhere/plinth");
  const parse = (...argv) => parseOptions(argv, { cwd });

  it("asks only for the template", () => {
    expect(parse("--template", "themes/cristal")).toEqual({
      template: join(cwd, "themes", "cristal"),
      motion: "always",
      pictures: "quality",
      seconds: 60,
      display: undefined,
      exe: undefined,
      hidden: false,
      windowsOff: false,
    });
  });

  it("takes them all, in any order", () => {
    expect(
      parse(
        ...["--exe", "../build/plinth.exe", "--seconds", "5", "--hidden", "--display", "\\\\.\\DISPLAY2"],
        ...["--windows-off", "on", "--motion", "reduced", "--pictures", "balanced", "--template", "panel.yaml"],
      ),
    ).toEqual({
      template: join(cwd, "panel.yaml"),
      motion: "reduced",
      pictures: "balanced",
      seconds: 5,
      display: "\\\\.\\DISPLAY2",
      exe: resolve(cwd, "..", "build", "plinth.exe"),
      hidden: true,
      windowsOff: true,
    });
  });

  it("takes `--hidden` alone, wherever it is", () => {
    const template = ["--template", "cristal"];
    for (const argv of [
      ["--hidden", ...template, "--seconds", "5"],
      [...template, "--hidden", "--seconds", "5"],
      [...template, "--seconds", "5", "--hidden"],
      ["--", "--hidden", ...template, "--seconds", "5"],
    ]) {
      expect(parse(...argv), argv.join(" ")).toEqual({
        template: join(cwd, "cristal"),
        motion: "always",
        pictures: "quality",
        seconds: 5,
        display: undefined,
        exe: undefined,
        hidden: true,
        windowsOff: false,
      });
    }
  });

  it("takes `--windows-off` with `on` or `off`", () => {
    expect(parse("--template", "cristal", "--windows-off", "on").windowsOff).toBe(true);
    expect(parse("--template", "cristal", "--windows-off", "off").windowsOff).toBe(false);
    for (const value of ["yes", "true", "On"]) {
      expect(() => parse("--template", "cristal", "--windows-off", value), value).toThrow(/--windows-off/);
    }
  });

  it("names a value after `--hidden`, which has none", () => {
    for (const value of ["yes", "true", "false", "7"]) {
      expect(() => parse("--template", "cristal", "--hidden", value), value).toThrow(new RegExp(`\\b${value}\\b`));
      expect(() => parse("--hidden", value, "--template", "cristal"), value).toThrow(new RegExp(`\\b${value}\\b`));
    }
  });

  it("leaves an absolute path as it is", () => {
    const [template, exe] = [resolve("/elsewhere/cristal"), resolve("/elsewhere/plinth.exe")];
    expect(parse("--template", template, "--exe", exe)).toMatchObject({ template, exe });
  });

  it("skips the `--` that pnpm can pass on", () => {
    expect(parse("--", "--template", "cristal", "--seconds", "5")).toMatchObject({
      template: join(cwd, "cristal"),
      seconds: 5,
    });
  });

  it("needs a template", () => {
    expect(() => parse()).toThrow(/--template/);
    expect(() => parse("--seconds", "5")).toThrow(/--template/);
  });

  it("names an option it does not know", () => {
    expect(() => parse("--template", "cristal", "--second", "5")).toThrow(/--second\b/);
    expect(() => parse("--template", "cristal", "mosaico")).toThrow(/mosaico/);
  });

  it.each(["--template", "--motion", "--seconds", "--display", "--exe", "--windows-off", "--pictures", "--script"])("names %s without its value", (option) => {
    const others = option === "--template" ? [] : ["--template", "cristal"];
    expect(() => parse(...others, option)).toThrow(option);
    // The next option is not its value.
    const next = option === "--motion" ? ["--seconds", "5"] : ["--motion", "always"];
    expect(() => parse(...others, option, ...next)).toThrow(option);
  });

  it("takes only the two motions", () => {
    expect(parse("--template", "cristal", "--motion", "always").motion).toBe("always");
    // `system` would measure whatever Windows says that day.
    for (const motion of ["system", "none", "Always"]) {
      expect(() => parse("--template", "cristal", "--motion", motion), motion).toThrow(/--motion/);
    }
  });

  it("takes how much the pictures move, as the settings do", () => {
    for (const pictures of ["quality", "balanced", "performance"]) {
      expect(parse("--template", "cristal", "--pictures", pictures).pictures).toBe(pictures);
    }
    for (const pictures of ["still", "Balanced", "15"]) {
      expect(() => parse("--template", "cristal", "--pictures", pictures), pictures).toThrow(/--pictures/);
    }
  });

  it("takes whole seconds, up to an hour", () => {
    for (const [text, seconds] of [
      ["1", 1],
      ["3600", 3600],
    ]) {
      expect(parse("--template", "cristal", "--seconds", text).seconds).toBe(seconds);
    }
    for (const text of ["0", "3601", "-5", "1.5", "5s", "many", "", "Infinity"]) {
      expect(() => parse("--template", "cristal", "--seconds", text), text).toThrow(/--seconds/);
    }
  });
});

describe("the settings of the Plinth that is measured", () => {
  const template = "cristal/";
  const users = Object.freeze({
    sidebar_side: "left",
    last_template: "mine/",
    monitor: "\\\\.\\DISPLAY2",
    full_screen: true,
    key_size: "large",
    layout: "fixed",
    motion: "reduced",
    keep_mouse_off: true,
  });

  it("shows the template as the user sees theirs", () => {
    expect(preferences(users, { motion: "always", pictures: "quality", template })).toEqual({
      sidebar_side: "left",
      last_template: template,
      monitor: "\\\\.\\DISPLAY2",
      full_screen: true,
      key_size: "large",
      layout: "fixed",
      motion: "always",
      moving_pictures: "quality",
      // The guard moves the mouse, and measuring never does.
      keep_mouse_off: false,
      // Nor does it move the windows, unless that is what is measured.
      keep_windows_off: false,
    });
  });

  it("moves the pictures as it is told, whatever the user has", () => {
    const others = { ...users, moving_pictures: "performance" };
    for (const pictures of ["quality", "balanced", "performance"]) {
      expect(preferences(others, { motion: "always", pictures, template }).moving_pictures).toBe(pictures);
    }
  });

  it("without the user's, is the window", () => {
    expect(preferences(undefined, { motion: "reduced", template })).toMatchObject({
      sidebar_side: "right",
      last_template: template,
      monitor: null,
      full_screen: false,
      motion: "reduced",
      keep_mouse_off: false,
      keep_windows_off: false,
    });
  });

  it("keeps the windows off only when asked to, whatever the user has", () => {
    for (const users of [undefined, { keep_windows_off: true }, { keep_windows_off: false }]) {
      for (const windowsOff of [true, false]) {
        const saved = preferences(users, { motion: "always", template, windowsOff });
        expect(saved.keep_windows_off, JSON.stringify({ users, windowsOff })).toBe(windowsOff);
        expect(saved.keep_mouse_off).toBe(false);
      }
    }
  });

  it("changes only the display with one asked for", () => {
    const display = "\\\\.\\DISPLAY3";
    const asked = { display, motion: "always", template };
    const without = preferences(users, { motion: "always", template });
    expect(preferences(users, asked)).toEqual({ ...without, monitor: display });
    expect(preferences({ ...users, full_screen: false }, asked)).toMatchObject({
      monitor: display,
      full_screen: false,
    });
    // Without the user's, a display is there to be covered.
    expect(preferences(undefined, asked)).toMatchObject({ monitor: display, full_screen: true });
  });

  it("is a file Plinth reads, whatever the user's lacks", () => {
    // `prefs.json` as the first versions wrote it, and none at all.
    for (const old of [{ sidebar_side: "left", last_template: null }, undefined]) {
      const saved = JSON.parse(JSON.stringify(preferences(old, { motion: "always", template })));
      expect(saved).toMatchObject({
        sidebar_side: old ? "left" : "right",
        last_template: template,
        monitor: null,
        full_screen: false,
        motion: "always",
        keep_mouse_off: false,
        keep_windows_off: false,
      });
      // Plinth takes them missing, but not `null`: it would drop the whole file.
      for (const name of ["key_size", "layout"]) {
        if (name in saved) expect(saved[name], name).toBeTypeOf("string");
      }
    }
  });
});

describe("the Plinth that is measured", () => {
  it("has a folder and a record of its own, and opens no debugging port", () => {
    const env = { PATH: "p", WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: "--remote-debugging-port=9333", PLINTH_TEST_DIR: "x" };
    expect(environment(env, { dir: "d", record: "r" })).toEqual({ PATH: "p", PLINTH_TEST_DIR: "d", PLINTH_TEST_RECORD: "r" });
    // One that was there for something else is not of this measure.
    const script = { ...env, PLINTH_TEST_SCRIPT: "y" };
    expect(environment(script, { dir: "d", record: "r" })).not.toHaveProperty("PLINTH_TEST_SCRIPT");
    expect(environment(script, { dir: "d", record: "r", script: "s.js" })).toMatchObject({ PLINTH_TEST_SCRIPT: "s.js" });
  });

  it("says when it did not open the template asked for", () => {
    expect(refusal("[1:ERROR] x\r\nplinth: `wide` did not load: page grid width needs 900px\r\n")).toMatch(
      /^`wide` did not load: page grid width needs 900px\s*$/,
    );
    expect(refusal("")).toBeUndefined();
    expect(refusal("plinth: could not check for another Plinth: x\n")).toBeUndefined();
  });
});

describe("what a measure cut short left", () => {
  it("goes when it is old, and the figures and everything else stay", () => {
    const all = mkdtempSync(join(tmpdir(), "measures-"));
    try {
      const old = Date.now() / 1000 - 3 * 60 * 60;
      for (const [name, time] of [
        ["measure-old", old],
        ["measure-now", Date.now() / 1000],
        ["data-other", old],
      ]) {
        mkdirSync(join(all, name, "data"), { recursive: true });
        writeFileSync(join(all, name, "data", "prefs.json"), "{}");
        writeFileSync(join(all, name, "result.json"), "{}");
        utimesSync(join(all, name), time, time);
      }

      forgetOldData(all);

      expect(existsSync(join(all, "measure-old", "data"))).toBe(false);
      expect(existsSync(join(all, "measure-old", "result.json"))).toBe(true);
      // One that may be running, and what is not a measure.
      expect(existsSync(join(all, "measure-now", "data", "prefs.json"))).toBe(true);
      expect(existsSync(join(all, "data-other", "data", "prefs.json"))).toBe(true);
      // The first measure of all has no folder yet.
      expect(() => forgetOldData(join(all, "missing"))).not.toThrow();
    } finally {
      rmSync(all, { recursive: true, force: true });
    }
  });
});

describe("the command", () => {
  const temporary = [];

  afterEach(() => {
    for (const dir of temporary.splice(0)) rmSync(dir, { recursive: true, force: true });
  });

  /** Runs node with `args`: its code and what it says. */
  const node = (...args) => {
    return spawnSync(process.execPath, args, { encoding: "utf8", timeout: 20_000 });
  };

  it("is `pnpm measure`", () => {
    const { scripts } = JSON.parse(readFileSync(join(here, "..", "package.json"), "utf8"));
    expect(scripts.measure).toBe("node scripts/measure.mjs");
  });

  it("does nothing when it is imported", () => {
    const code = `await import(${JSON.stringify(pathToFileURL(SCRIPT).href)}); console.log("imported");`;
    expect(node("--input-type=module", "--eval", code)).toMatchObject({ status: 0, stdout: "imported\n" });
  });

  it("ends with 2 and the reason for a bad option", () => {
    const { status, stderr } = node(SCRIPT, "--template", "cristal", "--seconds", "none");
    expect(stderr).toContain("--seconds");
    expect(status).toBe(2);
  });

  it("ends with 2 and says how to build the program when it is not there", () => {
    const dir = mkdtempSync(join(tmpdir(), "measure-"));
    temporary.push(dir);
    // Never without `--exe`: on a computer with the program built, it would open it.
    const { status, stderr } = node(
      SCRIPT,
      ...["--template", join(REFERENCE, "theme-cristal"), "--exe", join(dir, "plinth-tauri.exe")],
    );
    expect(stderr).toMatch(/cargo build .*-p plinth-tauri/);
    expect(stderr).toContain("custom-protocol,test-mode");
    expect(status).toBe(2);
  });
});
