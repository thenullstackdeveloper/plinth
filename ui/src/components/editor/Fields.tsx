import { type ReactNode, useId, useState } from "react";

export interface SelectFieldProps {
  name: string;
  value: string;
  disabled?: boolean;
  /** Whether its name is only for a screen reader, since what is around says it. */
  isNameHidden?: boolean;
  onPick: (value: string) => void;
  children: ReactNode;
}

/** One thing among several, with its name before it. */
export function SelectField({ name, value, disabled, isNameHidden, onPick, children }: SelectFieldProps) {
  const id = useId();
  return (
    <div className="editor__field">
      {!isNameHidden && <label htmlFor={id}>{name}</label>}
      <select
        id={id}
        className="settings-window__select"
        aria-label={isNameHidden ? name : undefined}
        value={value}
        disabled={disabled}
        onChange={(event) => onPick(event.target.value)}
      >
        {children}
      </select>
    </div>
  );
}

export interface NumberFieldProps {
  name: string;
  value: number;
  least: number;
  most: number;
  disabled?: boolean;
  isNameHidden?: boolean;
  /** What goes after it, `ms`. */
  unit?: string;
  onNumber: (value: number) => void;
}

/** A whole number between two. One that cannot be is not given, and goes when the field is left. */
export function NumberField(props: NumberFieldProps) {
  const { name, value, least, most, disabled, isNameHidden, unit, onNumber } = props;
  const id = useId();
  /** What is written, while it is not a number that can be. */
  const [written, setWritten] = useState<string | null>(null);
  const write = (text: string) => {
    const number = Number(text);
    const canBe = /^\d+$/.test(text) && number >= least && number <= most;
    setWritten(canBe ? null : text);
    if (canBe && number !== value) onNumber(number);
  };
  return (
    <div className="editor__field">
      {!isNameHidden && <label htmlFor={id}>{name}</label>}
      <input
        id={id}
        type="number"
        className="editor__number"
        aria-label={isNameHidden ? name : undefined}
        min={least}
        max={most}
        value={written ?? value}
        disabled={disabled}
        onChange={(event) => write(event.target.value)}
        onBlur={() => setWritten(null)}
      />
      {unit !== undefined && <span>{unit}</span>}
    </div>
  );
}
