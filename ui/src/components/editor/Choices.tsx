import type { ReactNode } from "react";

export interface ChoicesProps<T> {
  /** What is chosen, as its group is called. */
  name: string;
  options: { value: T; name: string; /** Why it cannot be chosen. */ why?: string | null }[];
  chosen: T | undefined;
  /** What the one chosen means. */
  meaning?: string;
  /** What goes with the one chosen, after them in their line if there is room. */
  children?: ReactNode;
  /** Whether what is around says already why some cannot be chosen. */
  areReasonsSaid?: boolean;
  disabled?: boolean;
  /** The attribute each one has its value in, to find it whatever the language. */
  attribute?: `data-${string}`;
  onChoose: (value: T) => void;
}

/** Why some of several cannot be chosen, a line for each reason. */
export function Reasons({ of }: { of: (string | null | undefined)[] }) {
  return [...new Set(of)].map(
    (why) =>
      why && (
        <p key={why} className="editor__hint">
          {why}
        </p>
      ),
  );
}

/** A row of buttons with one pressed. One that cannot be chosen is dimmed, and its reason is in a line under them. */
export function Choices<T extends string | number | null>({ name, options, chosen, meaning, children, areReasonsSaid, disabled, attribute, onChoose }: ChoicesProps<T>) {
  const group = (
    <div className="editor-choices" role="group" aria-label={name}>
      {options.map(({ value, name, why }) => (
        <button
          key={value ?? ""}
          type="button"
          className="editor-choices__one"
          {...(attribute && { [attribute]: value })}
          aria-pressed={value === chosen}
          aria-disabled={why ? true : undefined}
          disabled={disabled}
          onClick={() => !why && value !== chosen && onChoose(value)}
        >
          {name}
        </button>
      ))}
    </div>
  );
  return (
    <>
      {children ? (
        <div className="editor-choices__line">
          {group}
          {children}
        </div>
      ) : (
        group
      )}
      {meaning !== undefined && <p className="editor__hint">{meaning}</p>}
      {!areReasonsSaid && <Reasons of={options.map(({ why }) => why)} />}
    </>
  );
}
