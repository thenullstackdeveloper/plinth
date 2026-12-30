import type { EditButton, EditPage, EditPlace, EditTemplate } from "./adapters/panelApi";
import { placeKey } from "./store/editorStore";

/** The buttons of a page or of the sidebar. */
export const buttonsOn = (template: EditTemplate, place: EditPlace): EditButton[] =>
  template.buttons.filter((button) => placeKey(button.place) === placeKey(place));

/** Whether `button` covers the cell. */
const covers = ({ row, col, rowSpan, colSpan }: EditButton, atRow: number, atCol: number) =>
  atRow >= row && atRow < row + rowSpan && atCol >= col && atCol < col + colSpan;

/** The cells of `page` with no button, row by row. */
export function freeCells(template: EditTemplate, page: EditPage): [row: number, col: number][] {
  const buttons = buttonsOn(template, page.place);
  const cells = Array.from({ length: page.rows * page.cols }, (_, at): [number, number] => [
    Math.floor(at / page.cols),
    at % page.cols,
  ]);
  return cells.filter(([row, col]) => !buttons.some((button) => covers(button, row, col)));
}

/** The rows and the columns the buttons of `page` take: it cannot have fewer. */
export function usedSize(template: EditTemplate, page: EditPage): { rows: number; cols: number } {
  const buttons = buttonsOn(template, page.place);
  return {
    rows: Math.max(1, ...buttons.map(({ row, rowSpan }) => row + rowSpan)),
    cols: Math.max(1, ...buttons.map(({ col, colSpan }) => col + colSpan)),
  };
}

/** Why a button does not go somewhere; the texts say each one. */
export type WhyNotThere =
  /** From the sidebar to a page, or back. */
  | "sidebarApart"
  /** More than one button where it would go. */
  | "severalUnder"
  /** Part of it would be out of the page, or of what the sidebar can have. */
  | "noRoom"
  /** The other one does not fit where this one was. */
  | "noSwap";

export type Spot = { place: EditPlace; row: number; col: number };

const overlap = (a: EditButton, b: EditButton) =>
  a.row < b.row + b.rowSpan && b.row < a.row + a.rowSpan && a.col < b.col + b.colSpan && b.col < a.col + a.colSpan;

/**
 * `template` with the button `id` with its first cell at `to`: moved to a gap, or in the place of the one there,
 * which goes to its own. No page and no button changes its size.
 */
export function moved(
  template: EditTemplate,
  id: string,
  to: Spot,
  maxSidebar: number,
): { template: EditTemplate } | { why: WhyNotThere } {
  const button = template.buttons.find((one) => one.id === id);
  if (button === undefined) return { template };
  if ((button.place.kind === "sidebar") !== (to.place.kind === "sidebar")) return { why: "sidebarApart" };

  const there: EditButton = { ...button, ...to };
  const under = buttonsOn(template, to.place).filter((one) => one.id !== id && overlap(one, there));
  if (under.length > 1) return { why: "severalUnder" };
  const other = under.at(0);
  const { place, row, col } = button;
  const now = other === undefined ? [there] : [{ ...there, row: other.row, col: other.col }, { ...other, place, row, col }];

  const isInside = (one: EditButton) => {
    if (one.row < 0 || one.col < 0) return false;
    if (one.place.kind === "sidebar") return one.row < maxSidebar;
    const page = template.pages.find((page) => placeKey(page.place) === placeKey(one.place));
    return page !== undefined && one.row + one.rowSpan <= page.rows && one.col + one.colSpan <= page.cols;
  };
  if (!isInside(now[0])) return { why: "noRoom" };
  const buttons = template.buttons.map((one) => now.find(({ id }) => id === one.id) ?? one);
  const isFree = (one: EditButton) =>
    !buttons.some((each) => each.id !== one.id && placeKey(each.place) === placeKey(one.place) && overlap(each, one));
  if (!now.every((one) => isInside(one) && isFree(one))) return { why: "noSwap" };
  return { template: { ...template, buttons } };
}

/**
 * `moved`, a cell further: `rows` or `cols`, which are -1, 0 or 1. A wide button that meets another one in its way
 * goes past it, which takes the cells it leaves. Null when it would leave the page.
 */
export function nudged(
  template: EditTemplate,
  button: EditButton,
  { rows, cols }: { rows: number; cols: number },
  maxSidebar: number,
): ReturnType<typeof moved> | null {
  if (button.place.kind === "sidebar" && cols !== 0) return null;
  const to = { place: button.place, row: button.row + rows, col: button.col + cols };
  const isBare = moved({ ...template, buttons: [button] }, button.id, to, maxSidebar);
  if ("why" in isBare) return null;
  const other = buttonsOn(template, button.place).find((one) => one.id !== button.id && overlap(one, { ...button, ...to }));
  const isBeside =
    other !== undefined &&
    (cols === 0
      ? other.col === button.col && other.colSpan === button.colSpan
      : other.row === button.row && other.rowSpan === button.rowSpan);
  if (!isBeside) return moved(template, button.id, to, maxSidebar);
  // The two of them take the same cells as before, the other way round.
  const before = rows + cols > 0;
  const [first, second] = before ? [other, button] : [button, other];
  const start = before ? button : other;
  const placed = [
    { ...first, row: start.row, col: start.col },
    {
      ...second,
      row: start.row + (rows === 0 ? 0 : first.rowSpan),
      col: start.col + (cols === 0 ? 0 : first.colSpan),
    },
  ];
  return {
    template: { ...template, buttons: template.buttons.map((one) => placed.find(({ id }) => id === one.id) ?? one) },
  };
}

/** Why a button is not of a size; the texts say each one. */
export type WhyNotThatSize =
  /** Part of it would be out of the page. */
  | "pageEnds"
  /** Another one is in the way. */
  | "inTheWay"
  /** It would have no cells. */
  | "oneCell"
  /** In the sidebar they are all of one size. */
  | "sidebarSize";

/** How many rows and columns a button takes. */
export type Size = { rowSpan: number; colSpan: number };

const pageOf = (template: EditTemplate, { place }: EditButton) =>
  template.pages.find((page) => placeKey(page.place) === placeKey(place));

const endsInside = (page: EditPage | undefined, { row, col, rowSpan, colSpan }: EditButton) =>
  page !== undefined && row + rowSpan <= page.rows && col + colSpan <= page.cols;

/** `template` with the button `id` of that size, from its first cell; or why not, and which one is in the way. */
export function resized(
  template: EditTemplate,
  id: string,
  { rowSpan, colSpan }: Size,
): { template: EditTemplate } | { why: WhyNotThatSize; by?: string } {
  const button = template.buttons.find((one) => one.id === id);
  if (button === undefined) return { template };
  if (button.place.kind === "sidebar") return { why: "sidebarSize" };
  if (rowSpan < 1 || colSpan < 1) return { why: "oneCell" };
  const there: EditButton = { ...button, rowSpan, colSpan };
  // It goes first: there is nothing to take out of the way that would mend it.
  if (!endsInside(pageOf(template, button), there)) return { why: "pageEnds" };
  const other = buttonsOn(template, button.place).find((one) => one.id !== id && overlap(one, there));
  if (other !== undefined) return { why: "inTheWay", by: other.id };
  return { template: { ...template, buttons: template.buttons.map((one) => (one.id === id ? there : one)) } };
}

/** Why a button is not duplicated; the texts say each one. */
export type WhyNoCopy =
  /** No cell of its page is free. */
  | "noGap"
  /** The sidebar has all it can have. */
  | "sidebarFull";

/**
 * `template` with a copy of the button `id`, called `newId`: in the first gap of its page where it fits as it is
 * or, without one, in the first cell that is free; in the sidebar, in the first free row. Or why not.
 */
export function duplicated(
  template: EditTemplate,
  id: string,
  newId: string,
  maxSidebar: number,
): { template: EditTemplate; id: string } | { why: WhyNoCopy } {
  const button = template.buttons.find((one) => one.id === id);
  if (button === undefined) return { template, id };
  const there = buttonsOn(template, button.place);
  const withIt = (its: Partial<EditButton>) => {
    const copy: EditButton = { ...button, ...its, id: newId, copyOf: button.copyOf ?? id };
    return { template: { ...template, buttons: [...template.buttons, copy] }, id: newId };
  };
  if (button.place.kind === "sidebar") {
    const row = Array.from({ length: maxSidebar }, (_, at) => at).find((at) => !there.some((one) => one.row === at));
    return row === undefined || there.length >= maxSidebar ? { why: "sidebarFull" } : withIt({ row });
  }
  const page = pageOf(template, button);
  const free = page === undefined ? [] : freeCells(template, page);
  const cell = free.find(([row, col]) => {
    const copy = { ...button, row, col };
    return endsInside(page, copy) && !there.some((one) => overlap(one, copy));
  });
  if (cell !== undefined) return withIt({ row: cell[0], col: cell[1] });
  const small = free.at(0);
  return small === undefined ? { why: "noGap" } : withIt({ row: small[0], col: small[1], rowSpan: 1, colSpan: 1 });
}

/** Why what was asked of a button was not done, and which other one is in the way, by its id. */
export type NotDone = { why: WhyNotThere | WhyNotThatSize | WhyNoCopy; by?: string };
