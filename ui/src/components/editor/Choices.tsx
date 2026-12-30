export interface ChoicesProps<T> {
  /** What is chosen, as its group is called. */
  name: string;
  options: { value: T; name: string; /** Why it cannot be chosen. */ why?: string | null }[];
  chosen: T | undefined;
  /** What the one chosen means. */
  meaning?: string;
  disabled?: boolean;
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
export function Choices<T extends string | null>({ name, options, chosen, meaning, disabled, onChoose }: ChoicesProps<T>) {
  return (
    <>
      <div className="editor-choices" role="group" aria-label={name}>
        {options.map(({ value, name, why }) => (
          <button
            key={value ?? ""}
            type="button"
            className="editor-choices__one"
            aria-pressed={value === chosen}
            aria-disabled={why ? true : undefined}
            disabled={disabled}
            onClick={() => !why && value !== chosen && onChoose(value)}
          >
            {name}
          </button>
        ))}
      </div>
      {meaning !== undefined && <p className="editor__hint">{meaning}</p>}
      <Reasons of={options.map(({ why }) => why)} />
    </>
  );
}
