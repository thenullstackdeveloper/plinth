import { expect, test } from "vitest";

import type { EditButton, EditStep, EditTemplate } from "./adapters/panelApi";
import shared from "./testing/fixtures/edit-template.json";

/** The same template as `the_draft_goes_and_comes_back` in crates/plinth-tauri/src/editor.rs, in the types of the page. */
const steps: EditStep[] = [
  { kind: "keys", keys: ["shift+m"], holdMs: 800 },
  { kind: "wait", ms: 200 },
  { kind: "keys", keys: ["c", "b"], holdMs: null },
  { kind: "app", action: "app.back" },
  { kind: "other", action: "demo.open_map" },
];

const plain = (id: string, col: number): EditButton => ({
  id,
  place: { kind: "page", folder: null, page: "main" },
  row: 0,
  col,
  rowSpan: 1,
  colSpan: 1,
  label: id,
  labelLanguage: null,
  tap: null,
  longPress: null,
  doubleTap: null,
  faces: [],
  shows: false,
  hasLook: false,
  keysLanguage: null,
  changesEveryLanguage: false,
  onPanel: { kind: "shown" },
  icon: null,
});

const EVERY_KIND: EditTemplate = {
  pages: [
    { place: { kind: "page", folder: null, page: "main" }, name: "Main", rows: 2, cols: 6, minRows: 1, minCols: 6 },
    { place: { kind: "page", folder: "raid", page: "marks" }, name: null, rows: 1, cols: 1, minRows: 0, minCols: 0 },
  ],
  folders: [{ id: "raid", name: "Raid", parent: "outer" }],
  buttons: [
    {
      ...plain("all", 0),
      rowSpan: 2,
      labelLanguage: "es",
      keysLanguage: "es",
      changesEveryLanguage: true,
      tap: { kind: "keys", keys: ["m"] },
      longPress: { kind: "steps", steps },
      doubleTap: { kind: "loop", steps, asKeys: false, everyMs: 2000 },
      hasLook: true,
      icon: 3,
    },
    {
      ...plain("light", 1),
      tap: { kind: "other", action: "demo.open_bags" },
      shows: true,
      onPanel: { kind: "noLauncher", name: "discord" },
      faces: [
        { value: "on", label: "On", tap: { kind: "keys", keys: ["l"] } },
        { value: "above 80", label: null, tap: null },
      ],
    },
    { ...plain("run", 2), tap: { kind: "hold", key: "w" } },
    { ...plain("zoom", 3), tap: { kind: "repeat", keys: ["shift+z"], everyMs: 120 } },
    {
      ...plain("farm", 4),
      tap: { kind: "loop", steps: [{ kind: "keys", keys: ["f"], holdMs: null }], asKeys: true, everyMs: 1500 },
    },
    {
      ...plain("away", 0),
      place: { kind: "page", folder: "raid", page: "marks" },
      tap: { kind: "app", action: "app.home" },
      onPanel: { kind: "leadsNowhere" },
    },
    { ...plain("lock", 0), place: { kind: "sidebar" } },
  ],
  longPressMs: 400,
  doubleTapMs: 300,
};

test("the draft has the shape Rust gives and takes", () => {
  expect(EVERY_KIND).toEqual(shared);
});
