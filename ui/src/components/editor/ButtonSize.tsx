import type { EditButton } from "../../adapters/panelApi";
import type { Size } from "../../buttonPlaces";
import { useSay } from "../../keyNames";

export interface ButtonSizeProps {
  button: EditButton;
  disabled?: boolean;
  onSize: (size: Size) => void;
}

/** How many rows and columns a button takes. One more is always asked for: what is in its way is said then. */
export function ButtonSize({ button, disabled, onSize }: ButtonSizeProps) {
  const say = useSay();
  const { rowSpan, colSpan } = button;
  const sides = [
    { name: say.height, now: rowSpan, less: say.rowLess, more: say.rowMore, to: (rowSpan: number) => ({ rowSpan, colSpan }) },
    { name: say.width, now: colSpan, less: say.columnLess, more: say.columnMore, to: (colSpan: number) => ({ rowSpan, colSpan }) },
  ];
  return (
    <div className="look-panel__row" role="group" aria-label={say.size}>
      <span className="look-panel__label">{say.size}</span>
      {sides.map(({ name, now, less, more, to }) => (
        <div key={name} className="page-size__side">
          <span>{name}</span>
          <button
            type="button"
            className="page-size__step"
            aria-label={less}
            title={less}
            disabled={disabled || now <= 1}
            onClick={(event) => {
              // At one cell it is off, and the focus would be nowhere.
              if (now === 2) event.currentTarget.parentElement?.querySelector<HTMLElement>("button:last-child")?.focus();
              onSize(to(now - 1));
            }}
          >
            −
          </button>
          <span className="page-size__now">{now}</span>
          <button
            type="button"
            className="page-size__step"
            aria-label={more}
            title={more}
            disabled={disabled}
            onClick={() => onSize(to(now + 1))}
          >
            +
          </button>
        </div>
      ))}
    </div>
  );
}
