import type { EditStep } from "../../adapters/panelApi";
import { useSay } from "../../keyNames";
import { macroMs, MOST } from "../../macroTime";

export interface MacroMeterProps {
  steps: EditStep[];
}

/** How many steps a macro has and how long it takes, of the most it can. */
export function MacroMeter({ steps }: MacroMeterProps) {
  const say = useSay();
  const ms = macroMs(steps);
  const isOver = steps.length > MOST.steps || ms > MOST.ms;
  return (
    <div className="macro-meter" data-over={isOver || undefined}>
      <div className="macro-meter__lines">
        <span>{say.stepsOf(steps.length, MOST.steps)}</span>
        <span>{say.msOf(ms, MOST.ms)}</span>
      </div>
      <div className="macro-meter__bar">
        <div style={{ width: `${Math.min(100, (ms / MOST.ms) * 100)}%` }} />
      </div>
    </div>
  );
}
