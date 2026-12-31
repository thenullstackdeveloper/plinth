import { expect, test } from "vitest";

import type { EditButton, Editor, EditPage, EditPlace, EditTemplate } from "./adapters/panelApi";
import { duplicated, moved, nudged, resized, type Spot, type WhyNotThere } from "./buttonPlaces";
import editorFixture from "./testing/fixtures/editor.json";

const FIXTURE = editorFixture as Editor;
const [ANY] = FIXTURE.template.buttons;

const MAX_SIDEBAR = 5;
const SIDEBAR: EditPlace = { kind: "sidebar" };
const MAIN: EditPlace = { kind: "page", folder: null, page: "main" };
const SECOND: EditPlace = { kind: "page", folder: null, page: "second" };
/** Named as the main one, in a folder. */
const INSIDE: EditPlace = { kind: "page", folder: "box", page: "main" };

const pageOf = (place: EditPlace, rows: number, cols: number): EditPage => ({
  place,
  name: null,
  nameLanguage: null,
  rows,
  cols,
  minRows: 0,
  minCols: 0,
  background: null,
});

const at = (place: EditPlace, row: number, col: number): Spot => ({ place, row, col });

/** A button at `spot`, of one cell unless `size` says so. */
const button = (id: string, spot: Spot, [rowSpan, colSpan]: [rows: number, cols: number] = [1, 1]): EditButton => ({
  ...ANY,
  id,
  label: id,
  ...spot,
  rowSpan,
  colSpan,
});

/** A main page of 2 rows and 4 columns, a second one and one in a folder of 1 × 2, with `buttons`. */
const templateOf = (...buttons: EditButton[]): EditTemplate => ({
  ...FIXTURE.template,
  pages: [pageOf(MAIN, 2, 4), pageOf(SECOND, 1, 2), pageOf(INSIDE, 1, 2)],
  folders: [{ id: "box", name: "Box", nameLanguage: null, afterPress: "close", parent: null }],
  buttons,
});

/** In the order of their ids: the one they have in the template says nothing. */
const sorted = (template: EditTemplate): EditTemplate => ({
  ...template,
  buttons: [...template.buttons].sort((a, b) => a.id.localeCompare(b.id)),
});

/** Checks that moving `id` to `to` leaves the buttons of `spots` there, and the rest of the template as it was. */
function expectMoved(before: EditTemplate, id: string, to: Spot, spots: Record<string, Spot>): void {
  const asItWas = structuredClone(before);
  const result = moved(before, id, to, MAX_SIDEBAR);
  if ("why" in result) throw new Error(`${id} was not moved: ${result.why}`);
  const buttons = asItWas.buttons.map((one) => ({ ...one, ...spots[one.id] }));
  expect(sorted(result.template)).toEqual(sorted({ ...asItWas, buttons }));
  expect(before, "the one it was given is not touched").toEqual(asItWas);
}

function expectRefused(before: EditTemplate, id: string, to: Spot, why: WhyNotThere, maxSidebar = MAX_SIDEBAR): void {
  const asItWas = structuredClone(before);
  expect(moved(before, id, to, maxSidebar)).toEqual({ why });
  expect(before, "the one it was given is not touched").toEqual(asItWas);
}

test("a button goes to a gap, and the others stay", () => {
  const template = templateOf(button("a", at(MAIN, 0, 0)), button("b", at(MAIN, 0, 1)));
  expectMoved(template, "a", at(MAIN, 1, 3), { a: at(MAIN, 1, 3) });
});

test("the same spot gives the same template", () => {
  const template = templateOf(button("a", at(MAIN, 0, 0), [1, 2]), button("b", at(MAIN, 1, 0)), button("s", at(SIDEBAR, 2, 0)));
  expectMoved(template, "a", at(MAIN, 0, 0), {});
  expectMoved(template, "s", at(SIDEBAR, 2, 0), {});
});

test("two buttons change places", () => {
  const template = templateOf(button("a", at(MAIN, 0, 0)), button("b", at(MAIN, 1, 2)), button("c", at(MAIN, 0, 1)));
  expectMoved(template, "a", at(MAIN, 1, 2), { a: at(MAIN, 1, 2), b: at(MAIN, 0, 0) });
});

test("a wide button is not in its own way", () => {
  const template = templateOf(button("wide", at(MAIN, 0, 0), [1, 2]));
  expectMoved(template, "wide", at(MAIN, 0, 1), { wide: at(MAIN, 0, 1) });
});

test("a tall button is not in its own way", () => {
  const template = templateOf(button("tall", at(INSIDE, 0, 0), [2, 1]));
  template.pages[2] = pageOf(INSIDE, 3, 1);
  expectMoved(template, "tall", at(INSIDE, 1, 0), { tall: at(INSIDE, 1, 0) });
});

test("buttons of another width change places when both fit, and keep their size", () => {
  const template = templateOf(button("wide", at(MAIN, 0, 0), [1, 2]), button("one", at(MAIN, 1, 2)));
  const spots = { wide: at(MAIN, 1, 2), one: at(MAIN, 0, 0) };
  expectMoved(template, "wide", at(MAIN, 1, 2), spots);
  expectMoved(template, "one", at(MAIN, 0, 0), spots);
});

test("any cell of the other button is its first one", () => {
  const template = templateOf(button("big", at(MAIN, 0, 0), [2, 2]), button("one", at(SECOND, 0, 0)));
  // Large enough for the big one.
  template.pages[1] = pageOf(SECOND, 2, 2);
  for (const [row, col] of [
    [0, 0],
    [0, 1],
    [1, 0],
    [1, 1],
  ]) {
    expectMoved(template, "one", at(MAIN, row, col), { one: at(MAIN, 0, 0), big: at(SECOND, 0, 0) });
  }
});

for (const { name, to } of [
  { name: "a column more", to: at(MAIN, 0, 4) },
  { name: "a row more", to: at(MAIN, 2, 0) },
  { name: "a column less", to: at(MAIN, 0, -1) },
  { name: "a row less", to: at(MAIN, -1, 0) },
]) {
  test(`${name} than the page has is no room`, () => {
    expectRefused(templateOf(button("a", at(MAIN, 0, 0))), "a", to, "noRoom");
  });
}

test("a part out of the page is no room", () => {
  const template = templateOf(
    button("wide", at(MAIN, 0, 0), [1, 2]),
    button("tall", at(MAIN, 0, 2), [2, 1]),
  );
  // The first cell is free in both.
  expectRefused(template, "wide", at(MAIN, 1, 3), "noRoom");
  expectRefused(template, "tall", at(MAIN, 1, 3), "noRoom");
});

test("two buttons under it are too many", () => {
  const template = templateOf(
    button("wide", at(MAIN, 0, 0), [1, 2]),
    button("a", at(MAIN, 1, 1)),
    button("b", at(MAIN, 1, 2)),
  );
  expectRefused(template, "wide", at(MAIN, 1, 1), "severalUnder");
});

test("the other one has to fit where this one was", () => {
  const atTheEdge = templateOf(button("wide", at(MAIN, 0, 0), [1, 2]), button("one", at(MAIN, 1, 3)));
  expectRefused(atTheEdge, "one", at(MAIN, 0, 0), "noSwap");

  const byAnother = templateOf(
    button("wide", at(MAIN, 0, 0), [1, 2]),
    button("one", at(MAIN, 1, 1)),
    button("next", at(MAIN, 1, 2)),
  );
  expectRefused(byAnother, "one", at(MAIN, 0, 0), "noSwap");
});

test("two that would be one over the other do not change places", () => {
  const template = templateOf(button("two", at(MAIN, 0, 0), [1, 2]), button("three", at(MAIN, 0, 2), [1, 3]));
  template.pages[0] = pageOf(MAIN, 1, 5);
  expectRefused(template, "two", at(MAIN, 0, 2), "noSwap");
});

test("the first reason is the one said", () => {
  // Over two, and with a part out.
  const several = templateOf(
    button("long", at(MAIN, 0, 0), [1, 3]),
    button("a", at(MAIN, 1, 2)),
    button("b", at(MAIN, 1, 3)),
  );
  expectRefused(several, "long", at(MAIN, 1, 2), "severalUnder");

  // Neither of the two fits where the other is.
  const neither = templateOf(button("wide", at(MAIN, 1, 0), [1, 2]), button("tall", at(MAIN, 0, 3), [2, 1]));
  expectRefused(neither, "wide", at(MAIN, 0, 3), "noRoom");

  // From the sidebar to where there is no page.
  expectRefused(templateOf(button("s", at(SIDEBAR, 0, 0))), "s", at(MAIN, 9, 9), "sidebarApart");
});

test("a button goes to a gap of another page", () => {
  const template = templateOf(button("a", at(MAIN, 0, 0)), button("b", at(SECOND, 0, 0)));
  expectMoved(template, "a", at(SECOND, 0, 1), { a: at(SECOND, 0, 1) });
});

test("a button changes places with one of another page", () => {
  const template = templateOf(button("a", at(MAIN, 1, 3)), button("b", at(SECOND, 0, 1)));
  expectMoved(template, "a", at(SECOND, 0, 1), { a: at(SECOND, 0, 1), b: at(MAIN, 1, 3) });
});

test("a page of a folder is not the one of the same name out of it", () => {
  // The same cell is taken in the main page, and free in the folder.
  const template = templateOf(button("a", at(MAIN, 1, 0)), button("b", at(MAIN, 0, 0)));
  expectMoved(template, "a", at(INSIDE, 0, 0), { a: at(INSIDE, 0, 0) });
});

test("the size that counts is the one of the page it goes to", () => {
  const template = templateOf(button("a", at(MAIN, 0, 0)), button("b", at(SECOND, 0, 0)));
  expectRefused(template, "a", at(SECOND, 1, 0), "noRoom");
  expectMoved(template, "b", at(MAIN, 1, 3), { b: at(MAIN, 1, 3) });
});

test("those of the sidebar change places, and go to a free slot up to the last", () => {
  const template = templateOf(button("s", at(SIDEBAR, 0, 0)), button("t", at(SIDEBAR, 1, 0)), button("a", at(MAIN, 0, 0)));
  expectMoved(template, "s", at(SIDEBAR, 1, 0), { s: at(SIDEBAR, 1, 0), t: at(SIDEBAR, 0, 0) });
  expectMoved(template, "s", at(SIDEBAR, 4, 0), { s: at(SIDEBAR, 4, 0) });
  expectRefused(template, "s", at(SIDEBAR, 5, 0), "noRoom");
  expectRefused(template, "s", at(SIDEBAR, 2, 0), "noRoom", 2);
});

test("a button does not go from the sidebar to a page, nor back", () => {
  const template = templateOf(button("s", at(SIDEBAR, 0, 0)), button("a", at(MAIN, 0, 0)));
  // To a gap, and to a button.
  expectRefused(template, "s", at(MAIN, 1, 1), "sidebarApart");
  expectRefused(template, "s", at(MAIN, 0, 0), "sidebarApart");
  expectRefused(template, "a", at(SIDEBAR, 1, 0), "sidebarApart");
  expectRefused(template, "a", at(SIDEBAR, 0, 0), "sidebarApart");
});

test("a wide button that meets another one in its way goes past it", () => {
  const wide = button("wide", at(MAIN, 0, 0), [1, 2]);
  const template = templateOf(wide, button("one", at(MAIN, 0, 2)));
  const right = nudged(template, wide, { rows: 0, cols: 1 }, MAX_SIDEBAR) as { template: EditTemplate };
  const spots = (of: EditTemplate) => Object.fromEntries(of.buttons.map(({ id, row, col }) => [id, [row, col]]));
  expect(spots(right.template)).toEqual({ wide: [0, 1], one: [0, 0] });
  // And back.
  const now = right.template.buttons.find(({ id }) => id === "wide")!;
  const left = nudged(right.template, now, { rows: 0, cols: -1 }, MAX_SIDEBAR) as { template: EditTemplate };
  expect(spots(left.template)).toEqual({ wide: [0, 0], one: [0, 2] });
});

test("past the edge, and out of the only column of the sidebar, a button does not go", () => {
  const map = button("map", at(MAIN, 0, 0));
  const lock = button("lock", at(SIDEBAR, 0, 0));
  const template = templateOf(map, lock);
  for (const by of [{ rows: -1, cols: 0 }, { rows: 0, cols: -1 }]) {
    expect(nudged(template, map, by, MAX_SIDEBAR)).toBeNull();
  }
  for (const cols of [-1, 1]) expect(nudged(template, lock, { rows: 0, cols }, MAX_SIDEBAR)).toBeNull();
});

// --- The size of a button ---

type Size = [rowSpan: number, colSpan: number];

/** Checks that `id` can be of that size: only its size changes. */
function expectResized(before: EditTemplate, id: string, [rowSpan, colSpan]: Size): void {
  const asItWas = structuredClone(before);
  const buttons = asItWas.buttons.map((one) => (one.id === id ? { ...one, rowSpan, colSpan } : one));
  const result = resized(before, id, { rowSpan, colSpan });
  if ("why" in result) throw new Error(`${id} cannot be ${rowSpan} × ${colSpan}: ${result.why}`);
  expect(sorted(result.template)).toEqual(sorted({ ...asItWas, buttons }));
  expect(before, "the one it was given is not touched").toEqual(asItWas);
}

function expectNotResized(before: EditTemplate, id: string, [rowSpan, colSpan]: Size, why: ReturnType<typeof resized>): void {
  const asItWas = structuredClone(before);
  expect(resized(before, id, { rowSpan, colSpan }), `${rowSpan} × ${colSpan}`).toEqual(why);
  expect(before, "the one it was given is not touched").toEqual(asItWas);
}

test("it_does_not_grow_over_another", () => {
  const template = templateOf(
    button("a", at(MAIN, 0, 0)),
    button("beside", at(MAIN, 0, 2)),
    button("below", at(MAIN, 1, 1)),
    // In the same cells of other pages, one of them of the same name.
    button("second", at(SECOND, 0, 1)),
    button("inside", at(INSIDE, 0, 1)),
    button("s", at(SIDEBAR, 1, 0)),
  );
  // Up to each of them, and not one cell more.
  expectResized(template, "a", [1, 2]);
  expectNotResized(template, "a", [1, 3], { why: "inTheWay", by: "beside" });
  expectResized(template, "a", [2, 1]);
  expectNotResized(template, "a", [2, 2], { why: "inTheWay", by: "below" });
});

test("one that reaches its cells from elsewhere is in the way too", () => {
  const template = templateOf(button("tall", at(MAIN, 0, 1), [2, 1]), button("a", at(MAIN, 1, 0)), button("b", at(MAIN, 1, 2)));
  expectNotResized(template, "a", [1, 2], { why: "inTheWay", by: "tall" });
  expectResized(template, "b", [1, 2]);
});

test("it_does_not_leave_the_page", () => {
  const template = templateOf(button("a", at(MAIN, 0, 2)), button("low", at(MAIN, 1, 0)));
  expectResized(template, "a", [2, 2]);
  expectNotResized(template, "a", [1, 3], { why: "pageEnds" });
  expectNotResized(template, "a", [3, 1], { why: "pageEnds" });
  expectResized(template, "low", [1, 4]);
  expectNotResized(template, "low", [2, 1], { why: "pageEnds" });
  // The page that counts is its own.
  expectNotResized(templateOf(button("in", at(INSIDE, 0, 0))), "in", [2, 1], { why: "pageEnds" });
});

test("out of the page and over another one, what is said is that the page ends", () => {
  const template = templateOf(button("a", at(MAIN, 0, 2)), button("b", at(MAIN, 0, 3)), button("c", at(MAIN, 1, 2)));
  expectNotResized(template, "a", [1, 2], { why: "inTheWay", by: "b" });
  expectNotResized(template, "a", [1, 3], { why: "pageEnds" });
  expectNotResized(template, "a", [3, 1], { why: "pageEnds" });
});

test("it_does_not_shrink_under_one_cell", () => {
  const template = templateOf(button("big", at(MAIN, 0, 0), [2, 2]));
  expectResized(template, "big", [1, 2]);
  expectResized(template, "big", [2, 1]);
  expectResized(template, "big", [1, 1]);
  expectNotResized(template, "big", [0, 2], { why: "oneCell" });
  expectNotResized(template, "big", [2, 0], { why: "oneCell" });
});

test("the_sidebar_has_no_size", () => {
  const template = templateOf(button("s", at(SIDEBAR, 0, 0)), button("a", at(MAIN, 0, 0)));
  expectNotResized(template, "s", [2, 1], { why: "sidebarSize" });
  expectNotResized(template, "s", [1, 2], { why: "sidebarSize" });
});

// --- A copy of a button ---

/** Checks that the copy of `id` is all it is, but for `its`, and that the rest stays. */
function expectCopied(before: EditTemplate, id: string, its: Partial<EditButton>): void {
  const asItWas = structuredClone(before);
  const first = asItWas.buttons.find((one) => one.id === id)!;
  const result = duplicated(before, id, "new", MAX_SIDEBAR);
  if ("why" in result) throw new Error(`${id} was not copied: ${result.why}`);
  expect(result.id).toBe("new");
  const copy = { ...first, id: "new", copyOf: id, ...its };
  expect(sorted(result.template)).toEqual(sorted({ ...asItWas, buttons: [...asItWas.buttons, copy] }));
  expect(before, "the one it was given is not touched").toEqual(asItWas);
}

test("a_copy_takes_the_first_gap_of_its_size", () => {
  const dressed: Partial<EditButton> = {
    label: "Atlas",
    longPress: { kind: "keys", keys: ["n"] },
    look: { ...ANY.look, tone: "info", style: { "color.button.border": "#ffffff" }, sublabel: "Of the world" },
  };
  const template = templateOf(
    { ...button("wide", at(MAIN, 0, 0), [1, 2]), ...dressed },
    // It leaves one cell before the gap of two.
    button("one", at(MAIN, 0, 3)),
    button("two", at(MAIN, 1, 0)),
  );
  expectCopied(template, "wide", { row: 1, col: 1 });
  expectCopied(template, "one", { row: 0, col: 2 });
  // A tall one needs both rows.
  const tall = templateOf(button("tall", at(MAIN, 0, 0), [2, 1]), button("one", at(MAIN, 1, 1)));
  expectCopied(tall, "tall", { row: 0, col: 2 });
});

test("a copy goes to its own page, and to no other of the same name", () => {
  const template = templateOf(button("a", at(MAIN, 0, 0)), button("in", at(INSIDE, 0, 0)));
  expectCopied(template, "in", { row: 0, col: 1 });
});

test("a_copy_that_only_fits_small_is_one_cell", () => {
  // Three cells free, and no two of them together in a row.
  const template = templateOf(button("wide", at(MAIN, 0, 0), [1, 2]), button("a", at(MAIN, 0, 3)), button("b", at(MAIN, 1, 1)), button("c", at(MAIN, 1, 3)));
  expectCopied(template, "wide", { row: 0, col: 2, rowSpan: 1, colSpan: 1 });
  // With two together, it is as it was.
  const roomier = { ...template, buttons: template.buttons.filter(({ id }) => id !== "c") };
  expectCopied(roomier, "wide", { row: 1, col: 2, rowSpan: 1, colSpan: 2 });
});

test("without_a_gap_it_says_so", () => {
  const full = templateOf(button("a", at(SECOND, 0, 0)), button("b", at(SECOND, 0, 1)));
  expect(duplicated(full, "a", "new", MAX_SIDEBAR), "there are gaps in other pages").toEqual({ why: "noGap" });
  const covered = templateOf(button("wide", at(SECOND, 0, 0), [1, 2]));
  expect(duplicated(covered, "wide", "new", MAX_SIDEBAR)).toEqual({ why: "noGap" });
  expectCopied(templateOf(button("a", at(SECOND, 0, 0))), "a", { row: 0, col: 1 });
});

test("a_full_sidebar_says_so", () => {
  const upTo = (...rows: number[]) => templateOf(...rows.map((row) => button(`s${row}`, at(SIDEBAR, row, 0))));
  expect(duplicated(upTo(0, 1, 2, 3, 4), "s0", "new", MAX_SIDEBAR)).toEqual({ why: "sidebarFull" });
  // To the last slot, and to one between two of them.
  expectCopied(upTo(0, 1, 2, 3), "s0", { row: 4 });
  expectCopied(upTo(0, 1, 3), "s3", { row: 2 });
  expect(duplicated(upTo(0, 1), "s0", "new", 2), "as many as there can be").toEqual({ why: "sidebarFull" });
});

test("a sidebar with a button far down is full all the same", () => {
  const template = templateOf(button("s", at(SIDEBAR, 0, 0)), button("far", at(SIDEBAR, 4, 0)));
  expect(duplicated(template, "s", "new", 2)).toEqual({ why: "sidebarFull" });
  expectCopied(template, "s", { row: 1 });
});

test("a_copy_of_a_copy_comes_from_the_first", () => {
  const template = templateOf(button("a", at(MAIN, 0, 0)), { ...button("b", at(MAIN, 0, 1)), copyOf: "a" });
  expectCopied(template, "b", { row: 0, col: 2, copyOf: "a" });
});
