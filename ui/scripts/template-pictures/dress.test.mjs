// @vitest-environment node
import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { describe, expect, it } from "vitest";

import { SHEET } from "../contraband/sheet.mjs";
import { dress } from "./dress.mjs";

const TEMPLATES = new URL("../../../crates/plinth-tauri/bundled-templates/", import.meta.url);
const yamlOf = (name) => readFileSync(fileURLToPath(new URL(`${name}/template.yaml`, TEMPLATES)), "utf8");
const DESKTOP = yamlOf("desktop");

/** The sheet of Contraband once `change` has gone over it. */
function changed(change) {
  const sheet = structuredClone(SHEET);
  change(sheet);
  return sheet;
}

/** What `dress` says of `sheet`, which it has to refuse. */
function refused(sheet) {
  try {
    dress(DESKTOP, sheet);
  } catch (error) {
    expect(error).toBeInstanceOf(Error);
    return error.message;
  }
  throw new Error("it was not refused");
}

describe("a template dressed as another", () => {
  it("is the one of Contraband with its sheet, byte by byte", () => {
    expect(dress(DESKTOP, SHEET)).toBe(yamlOf("contraband"));
  });

  it.each([
    ["the home", "volume_up", (sheet) => delete sheet.home.cells.volume_up],
    ["a folder", "launch_razer", (sheet) => delete sheet.folders.games.cells.launch_razer],
    ["the sidebar", "mouse", (sheet) => delete sheet.sidebar.mouse],
  ])("is refused with a button of %s that the sheet has not", (_, id, without) => {
    expect(refused(changed(without))).toMatch(new RegExp(`\\b${id}\\b`));
  });

  it.each([
    // In cells that are free: what is wrong is the button.
    ["a folder", (sheet) => (sheet.folders.games.cells.launch_nobody = { at: [2, 8, 1, 2] })],
    ["the sidebar", (sheet) => (sheet.sidebar.launch_nobody = {})],
  ])("is refused with a button of %s that only the sheet has", (_, and) => {
    expect(refused(changed(and))).toMatch(/\blaunch_nobody\b/);
  });

  it("is refused with a button in the folder of another", () => {
    const moved = changed(({ folders: { games, media } }) => {
      media.cells.launch_razer = { ...games.cells.launch_razer, at: [2, 8, 1, 2] };
      delete games.cells.launch_razer;
    });
    expect(refused(moved)).toMatch(/\blaunch_razer\b/);
  });

  it.each([
    ["the same cell", (at) => at],
    ["a part of it", ([row, col, rows, cols]) => [row, col + 1, rows, cols]],
  ])("is refused with two buttons in %s", (_, of) => {
    const over = changed(({ folders: { games } }) => {
      games.cells.launch_razer.at = of(games.cells.launch_battlenet.at);
    });
    expect(refused(over)).toMatch(/\blaunch_(razer|battlenet)\b/);
  });
});
