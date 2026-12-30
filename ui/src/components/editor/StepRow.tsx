import type { ReactNode } from "react";

import { stepSummary } from "../../actionSummary";
import type { EditStep, EditTemplate } from "../../adapters/panelApi";
import { destinations } from "../../buttonAction";
import { useSay } from "../../keyNames";
import { MOST } from "../../macroTime";
import { NumberField, SelectField } from "./Fields";
import { KeyField } from "./KeyField";
import { Sign, type SignProps } from "./Signs";

/** How long a key is held at first. */
const HELD_MS = 500;

export interface StepRowProps {
  template: EditTemplate;
  step: EditStep;
  /** Its place, counting from 0, and how many there are. */
  index: number;
  count: number;
  disabled?: boolean;
  /** Where the one that is dragged would fall, if it is here. */
  drop?: "before" | "after";
  isDragged?: boolean;
  /** Whether what is wrong with the button is in this step. */
  isFaulty?: boolean;
  /** `join` says that it goes on with the change before. */
  onStep: (step: EditStep, join?: string) => void;
  onMove: (to: number) => void;
  onDuplicate: () => void;
  onRemove: () => void;
}

/** A step of a macro, with what it has in sight, to change it, move it, duplicate it or take it away. */
export function StepRow(props: StepRowProps) {
  const { template, step, index, count, disabled, drop, isDragged, isFaulty, onStep, onMove, onDuplicate, onRemove } = props;
  const say = useSay();
  const tools: { sign: SignProps["name"]; name: string; isOff: boolean; does: () => void }[] = [
    { sign: "up", name: say.moveUp, isOff: index === 0, does: () => onMove(index - 1) },
    { sign: "down", name: say.moveDown, isOff: index === count - 1, does: () => onMove(index + 1) },
    { sign: "copy", name: say.duplicate, isOff: count >= MOST.steps, does: onDuplicate },
    { sign: "remove", name: say.remove, isOff: count === 1, does: onRemove },
  ];
  const time = (name: string, value: number, put: (ms: number) => EditStep) => (
    <NumberField
      name={name}
      value={value}
      least={1}
      most={MOST.ms}
      disabled={disabled}
      isNameHidden
      unit={say.msUnit}
      onNumber={(ms) => onStep(put(ms), `step:${index}:${name}`)}
    />
  );
  const what = (): ReactNode => {
    if (step.kind === "wait") {
      return (
        <>
          <span>{say.aWait}</span>
          {time(say.waitFor, step.ms, (ms) => ({ ...step, ms }))}
        </>
      );
    }
    if (step.kind === "app") {
      const places = destinations(template, say);
      return (
        <SelectField
          name={say.whereTo}
          value={step.action}
          disabled={disabled}
          isNameHidden
          onPick={(action) => onStep({ kind: "app", action })}
        >
          {!places.some(({ action }) => action === step.action) && (
            <option value={step.action}>{stepSummary(step, template, say)}</option>
          )}
          {places.map(({ action, name }) => (
            <option key={action} value={action}>
              {name}
            </option>
          ))}
        </SelectField>
      );
    }
    if (step.kind === "other" || step.keys.length !== 1) {
      return <span>{stepSummary(step, template, say)}</span>;
    }
    const { holdMs } = step;
    return (
      <>
        <KeyField isShort keys={step.keys[0]} disabled={disabled} onKeys={(key) => onStep({ ...step, keys: [key] })} />
        <button
          type="button"
          className="editor-choices__one"
          aria-pressed={holdMs !== null}
          disabled={disabled}
          onClick={() => onStep({ ...step, holdMs: holdMs === null ? HELD_MS : null })}
        >
          {say.holdKey}
        </button>
        {holdMs !== null && time(say.heldFor, holdMs, (ms) => ({ ...step, holdMs: ms }))}
      </>
    );
  };
  return (
    <li className="step-row" data-dragged={isDragged || undefined} data-problem={isFaulty || undefined}>
      {drop !== undefined && <span className="step-list__drop" data-side={drop} />}
      <span className="step-row__grip" data-step={disabled ? undefined : index} aria-hidden="true">
        <Sign name="grip" />
      </span>
      <span className="step-row__number">{index + 1}</span>
      <div className="step-row__what">{what()}</div>
      <div className="step-row__tools">
        {tools.map(({ sign, name, isOff, does }) => (
          <button
            key={sign}
            type="button"
            className="step-row__tool"
            aria-label={name}
            title={name}
            disabled={disabled || isOff}
            onClick={does}
          >
            <Sign name={sign} />
          </button>
        ))}
      </div>
    </li>
  );
}
