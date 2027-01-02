import { expect, test } from "vitest";

import type { EditButton, EditStep, EditTemplate } from "./adapters/panelApi";
import { NO_LOOK } from "./look";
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
  look: NO_LOOK,
  copyOf: null,
  keysLanguage: null,
  changesEveryLanguage: false,
  onPanel: { kind: "shown" },
});

const EVERY_KIND: EditTemplate = {
  pages: [
    { place: { kind: "page", folder: null, page: "main" }, name: "Main", nameLanguage: "en", rows: 2, cols: 6, minRows: 1, minCols: 6, background: null },
    { place: { kind: "page", folder: "raid", page: "marks" }, name: null, nameLanguage: null, rows: 1, cols: 1, minRows: 0, minCols: 0, background: { kind: "file", path: "img/marks.png" } },
  ],
  folders: [{ id: "raid", name: "Raid", nameLanguage: "es", afterPress: "stay", parent: "outer" }],
  theme: { base: "neon", own: 3 },
  background: { kind: "file", path: "img/stone.png" },
  panelBackground: { kind: "new", id: 8 },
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
      look: {
        icon: { kind: "named", name: "game:lorc/crossed-swords" },
        image: { kind: "file", path: "img/fire.png" },
        hideLabel: true,
        tone: "group-3",
        style: { "color.button.background.rest": "#202020", "color.button.border": "#80808080" },
        sublabel: "Of the world",
      },
      copyOf: "first",
      apart: [
        { gesture: "tap", language: "en", shown: true, action: { kind: "app", action: "app.home" } },
        { gesture: "longPress", language: null, shown: false, action: { kind: "app", action: "app.back" } },
        { gesture: "doubleTap", language: "pt-BR", shown: false, action: { kind: "app", action: "app.home" } },
      ],
    },
    {
      ...plain("light", 1),
      tap: { kind: "other", action: "demo.open_bags" },
      shows: true,
      reads: { measure: "memory", unit: "gb" },
      onPanel: { kind: "noLauncher", name: "discord" },
      faces: [
        {
          value: "on",
          label: "On",
          labelLanguage: "es",
          tap: { kind: "keys", keys: ["l"] },
          look: { ...NO_LOOK, icon: { kind: "new", id: 7 }, tone: "danger" },
        },
        { value: "above 80", label: null, labelLanguage: null, tap: null, look: NO_LOOK },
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
    {
      ...plain("meter", 5),
      shows: true,
      widget: { name: "performance-meter", look: "gauge", params: { measure: "memory", round: true, steps: -3 }, hideValue: true },
    },
    { ...plain("lock", 0), place: { kind: "sidebar" } },
  ],
  longPressMs: 400,
  doubleTapMs: 300,
  widgetLooks: {
    "performance-meter": {
      radar: {
        signal: { kind: "colour", colour: "#7dffa080" },
        glass: { kind: "image", image: { kind: "new", id: 9 } },
        turn: { kind: "time", ms: 2500 },
      },
    },
  },
};

test("the draft has the shape Rust gives and takes", () => {
  expect(EVERY_KIND).toEqual(shared);
});
