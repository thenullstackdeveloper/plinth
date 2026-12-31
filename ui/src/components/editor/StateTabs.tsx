import { useSay } from "../../keyNames";
import { Choices } from "./Choices";
import { SelectField } from "./Fields";

export interface StateTabsProps {
  /** Those there are, by their names; `null` is the button itself. */
  states: { face: number | null; name: string }[];
  chosen: number | null;
  onChoose: (face: number | null) => void;
}

/** How many there is room for side by side: with more, they go in a list. */
const IN_A_ROW = 3;

/** The states of a button, to choose the one that is seen and changed. */
export function StateTabs({ states, chosen, onChoose }: StateTabsProps) {
  const say = useSay();
  if (states.length > IN_A_ROW) {
    const at = states.findIndex(({ face }) => face === chosen);
    return (
      <SelectField name={say.state} value={String(at)} onPick={(at) => onChoose(states[Number(at)].face)}>
        {states.map(({ face, name }, at) => (
          <option key={face} value={at}>
            {name}
          </option>
        ))}
      </SelectField>
    );
  }
  return (
    <div className="editor__field">
      <span>{say.state}</span>
      <Choices name={say.state} options={states.map(({ face, name }) => ({ value: face, name }))} chosen={chosen} onChoose={onChoose} />
    </div>
  );
}
