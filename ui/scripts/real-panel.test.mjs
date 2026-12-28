// @vitest-environment node
import { describe, expect, it } from "vitest";

import { between, descendants } from "../e2e/real/windows.mjs";

// The tests of the real panel only run on Windows; this is what can be checked without it.
describe("the processes under one", () => {
  const at = (second) => `2026-12-26T00:00:${String(second).padStart(2, "0")}.0000000Z`;
  const plinth = { pid: 10, parent: 1, name: "plinth-tauri.exe", started: at(10) };
  const browser = { pid: 11, parent: 10, name: "msedgewebview2.exe", started: at(11) };
  const page = { pid: 12, parent: 11, name: "msedgewebview2.exe", started: at(12) };

  it("are its children and theirs, whatever their order", () => {
    const other = { pid: 13, parent: 1, name: "notepad.exe", started: at(13) };
    expect(descendants([page, other, browser, plinth], 10)).toEqual([
      { pid: 10, name: "plinth-tauri.exe" },
      { pid: 11, name: "msedgewebview2.exe" },
      { pid: 12, name: "msedgewebview2.exe" },
    ]);
    expect(descendants([other], 10)).toEqual([]);
  });

  it("are not the orphans of one that had its number before", () => {
    const orphan = { pid: 9, parent: 10, name: "vctip.exe", started: at(5) };
    expect(descendants([orphan, plinth, browser], 10).map(({ name }) => name)).toEqual([
      "plinth-tauri.exe",
      "msedgewebview2.exe",
    ]);
  });

  it("have one that started in the same instant", () => {
    expect(descendants([plinth, { ...browser, started: plinth.started }], 10)).toHaveLength(2);
  });
});

describe("what there was between two moments", () => {
  const entries = [
    { at: 100, name: "a" },
    { at: 200, name: "b" },
    { at: 300, name: "c" },
  ];
  const names = (from, to) => between(entries, from, to).map(({ name }) => name);

  it("has what came before and was still there", () => {
    expect(names(150, 250)).toEqual(["a", "b"]);
    expect(names(400, 500)).toEqual(["c"]);
  });

  it("has neither what had gone nor what came later", () => {
    expect(names(200, 299)).toEqual(["b"]);
    expect(names(0, 50)).toEqual([]);
  });
});
