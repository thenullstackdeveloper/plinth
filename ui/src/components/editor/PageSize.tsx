import type { EditPage, Editor, EditTemplate } from "../../adapters/panelApi";
import { usedSize } from "../../buttonPlaces";
import { useSay } from "../../keyNames";

export interface PageSizeProps {
  template: EditTemplate;
  page: EditPage;
  /** The most that fit the panel, and its window. */
  limits: Pick<Editor, "maxRows" | "maxCols" | "windowRows" | "windowCols">;
  disabled?: boolean;
  onResize: (rows: number, cols: number) => void;
}

/** How many rows and columns a page has. The last one goes only if it is empty, and another comes only if it fits. */
export function PageSize({ template, page, limits, disabled, onResize }: PageSizeProps) {
  const say = useSay();
  const { rows, cols } = page;
  const used = usedSize(template, page);
  const sides = [
    {
      name: say.rows,
      now: rows,
      less: { name: say.rowLess, isOff: rows <= used.rows, does: () => onResize(rows - 1, cols) },
      more: { name: say.rowMore, isOff: rows >= limits.maxRows, does: () => onResize(rows + 1, cols) },
    },
    {
      name: say.columns,
      now: cols,
      less: { name: say.columnLess, isOff: cols <= used.cols, does: () => onResize(rows, cols - 1) },
      more: { name: say.columnMore, isOff: cols >= limits.maxCols, does: () => onResize(rows, cols + 1) },
    },
  ];
  const step = (sign: string, { name, isOff, does }: (typeof sides)[number]["less"]) => (
    <button
      type="button"
      className="page-size__step"
      aria-label={name}
      title={name}
      disabled={disabled || isOff}
      onClick={does}
    >
      {sign}
    </button>
  );
  return (
    <>
      <div className="page-size" role="group" aria-label={say.sizeOfPage}>
        {sides.map(({ name, now, less, more }) => (
          <div key={name} className="page-size__side">
            <span>{name}</span>
            {step("−", less)}
            <span className="page-size__now">{now}</span>
            {step("+", more)}
          </div>
        ))}
      </div>
      {(rows > limits.windowRows || cols > limits.windowCols) && <p className="editor__hint">{say.notInWindow}</p>}
    </>
  );
}
