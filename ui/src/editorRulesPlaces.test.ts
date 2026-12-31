import { expect, test } from "vitest";

import type { EditAction, EditButton, EditPlace, EditTemplate, Editor } from "./adapters/panelApi";
import { anotherTarget } from "./editorRules";
import { shut } from "./pagePlaces";
import editorFixture from "./testing/fixtures/editor.json";

const { template } = editorFixture as Editor;
const app = (action: string): EditAction => ({ kind: "app", action });
const RAID = "app.open_folder:raid";
const COMBAT = "app.go_to_page:combat";
const renamed = (name: string | null): EditTemplate => ({ ...template, folders: template.folders.map((folder) => ({ ...folder, name })) });

test("a place is the same in another template if it is called the same", () => {
  expect(anotherTarget(app(RAID), template, { [RAID]: "Raid" })).toBeNull();
  expect(anotherTarget(app(RAID), template, { [RAID]: "Potions" })).toBe("folder");
  expect(anotherTarget(app(COMBAT), template, { [COMBAT]: "Combat" })).toBeNull();
  expect(anotherTarget(app(COMBAT), template, { [COMBAT]: "Fishing" })).toBe("page");
  // What goes nowhere of the template is the same in all.
  for (const action of [app("app.home"), app("app.next_page"), { kind: "keys", keys: ["a"] } as EditAction]) {
    expect(anotherTarget(action, template, {})).toBeNull();
  }
});

test("of two folders without a name nobody knows that they are the same", () => {
  expect(anotherTarget(app(RAID), renamed(null), { [RAID]: null })).toBe("folder");
  expect(anotherTarget(app(RAID), renamed(null), { [RAID]: "Raid" })).toBe("folder");
  expect(anotherTarget(app(RAID), renamed("Raid"), { [RAID]: null })).toBe("folder");
});

test("the first step that goes to another place is the one that is told", () => {
  const steps: EditAction = {
    kind: "steps",
    steps: [
      { kind: "keys", keys: ["i"], holdMs: null },
      { kind: "app", action: COMBAT },
      { kind: "app", action: RAID },
    ],
  };
  expect(anotherTarget(steps, template, { [COMBAT]: "Combat", [RAID]: "Raid" })).toBeNull();
  expect(anotherTarget(steps, template, { [COMBAT]: "Combat", [RAID]: "Potions" })).toBe("folder");
  expect(anotherTarget(steps, template, { [COMBAT]: "Fishing", [RAID]: "Potions" })).toBe("page");
});

const back = template.buttons.find(({ id }) => id === "back")!;
const inFolder = back.place;
const withBack = (its: Partial<EditButton> | null): EditTemplate => ({
  ...template,
  buttons: template.buttons.flatMap((button) => (button !== back ? [button] : its === null ? [] : [{ ...button, ...its }])),
});
const sidebar: EditPlace = { kind: "sidebar" };

// As Rust counts it: each page has its own, in each language, or the sidebar has one for all.
test.each<{ name: string; its: Partial<EditButton> | null; isShut: boolean }>([
  { name: "the button that goes back", its: {}, isShut: false },
  { name: "without it", its: null, isShut: true },
  { name: "one that sends a key", its: { tap: { kind: "keys", keys: ["r"] } }, isShut: true },
  { name: "one that goes home", its: { tap: app("app.home") }, isShut: false },
  { name: "one that goes to a page", its: { tap: app(COMBAT) }, isShut: false },
  { name: "one that goes to the next page", its: { tap: app("app.next_page") }, isShut: true },
  { name: "a long press", its: { tap: { kind: "keys", keys: ["r"] }, longPress: app("app.back") }, isShut: false },
  { name: "a step of a macro", its: { tap: { kind: "steps", steps: [{ kind: "app", action: "app.back" }] } }, isShut: false },
  { name: "one of the sidebar", its: { place: sidebar }, isShut: false },
  { name: "one that sends a key in Spanish", its: { apart: [{ gesture: "tap", language: "es", shown: false, action: { kind: "keys", keys: ["r"] } }] }, isShut: true },
])("a page of a folder has a way out: $name", ({ its, isShut }) => {
  expect(shut(withBack(its))).toEqual(isShut ? [inFolder] : []);
});
