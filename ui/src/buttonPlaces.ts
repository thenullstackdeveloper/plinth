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
