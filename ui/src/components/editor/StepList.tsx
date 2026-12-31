import { useRef, useState } from "react";

import type { EditStep, EditTemplate } from "../../adapters/panelApi";
import { useSay } from "../../keyNames";
import { MOST } from "../../macroTime";
import { usePointerDrag } from "../../pointerDrag";
import { KeyField } from "./KeyField";
import { MacroMeter } from "./MacroMeter";
import { RecordButton } from "./RecordButton";
import { StepRow } from "./StepRow";

/** How long a wait is at first. */
const WAIT_MS = 200;
/** How near an end of the list a row is dragged to scroll it, and how much each time, in pixels. */
const EDGE = 24;
const SCROLLED = 12;

export interface StepListProps {
  template: EditTemplate;
  steps: EditStep[];
  /** Whether they go on a loop, or are of a state: nothing goes anywhere there. */
  inLoop: boolean;
  disabled?: boolean;
  /** The step with something wrong, counting from 1. */
  faulty?: number | null;
  /** `join` says that it goes on with the change before, to undo both at once. */
  onChange: (steps: EditStep[], join?: string) => void;
}

/** The steps of a macro, in order, how much of the most they take, and what adds another. */
export function StepList({ template, steps, inLoop, disabled, faulty = null, onChange }: StepListProps) {
  const say = useSay();
  /** Whether a row waits for its key: it is no step until it has one. */
  const [isAsking, setAsking] = useState(false);
  /** Why the last key was not recorded. */
  const [refused, setRefused] = useState<"unknown" | "altGr" | null>(null);
  const list = useRef<HTMLOListElement>(null);
  const hasRoom = steps.length < MOST.steps;
  const add = (step: EditStep, join?: string) => onChange([...steps, step], join);
  const move = (from: number, to: number) => {
    const rest = steps.filter((_, index) => index !== from);
    onChange([...rest.slice(0, to), steps[from], ...rest.slice(to)]);
  };

  const { dragged, at, props } = usePointerDrag<number>({
    from: (target) => target.closest<HTMLElement>("[data-step]")?.dataset.step ?? null,
    // Before how many rows it would fall: the ones whose middle is under the pointer.
    over: (_, y) => {
      const box = list.current;
      if (box === null) return null;
      const middles = [...box.children].slice(0, steps.length).map((row) => {
        const { top, height } = row.getBoundingClientRect();
        return top + height / 2;
      });
      return middles.filter((middle) => middle < y).length;
    },
    scroll: (_, y) => {
      const box = list.current;
      if (box === null) return false;
      const { top, bottom } = box.getBoundingClientRect();
      const before = box.scrollTop;
      box.scrollTop += y < top + EDGE ? -SCROLLED : y > bottom - EDGE ? SCROLLED : 0;
      return box.scrollTop !== before;
    },
    drop: (id, before) => {
      const from = Number(id);
      move(from, before > from ? before - 1 : before);
    },
  });
  const isLast = (index: number) => index === steps.length - 1;
  return (
    <>
      <ol ref={list} className="step-list" aria-label={say.stepsOfMacro} {...props}>
        {steps.map((step, index) => (
          <StepRow
            // They have no name, and their order is all that tells them apart.
            key={index}
            template={template}
            step={step}
            index={index}
            count={steps.length}
            disabled={disabled}
            drop={at === index ? "before" : at === steps.length && isLast(index) ? "after" : undefined}
            isFaulty={faulty === index + 1}
            isDragged={dragged === String(index)}
            onStep={(next, join) => onChange(steps.map((one, place) => (place === index ? next : one)), join)}
            onMove={(to) => move(index, to)}
            onDuplicate={() => onChange([...steps.slice(0, index + 1), step, ...steps.slice(index + 1)])}
            onRemove={() => onChange(steps.filter((_, place) => place !== index))}
          />
        ))}
        {isAsking && hasRoom && (
          <li className="step-row">
            <span className="step-row__number">{steps.length + 1}</span>
            <KeyField
              keys=""
              isAsking
              isShort
              onGiveUp={() => setAsking(false)}
              onKeys={(key) => {
                setAsking(false);
                add({ kind: "keys", keys: [key], holdMs: null });
              }}
            />
          </li>
        )}
      </ol>
      {steps.length === 0 && !isAsking && <p className="editor__hint">{say.noSteps}</p>}
      <div className="editor__adds" role="group" aria-label={say.addStep}>
        <button
          type="button"
          className="settings-window__button"
          disabled={disabled || !hasRoom}
          onClick={() => setAsking(true)}
        >
          {say.aKey}
        </button>
        <button
          type="button"
          className="settings-window__button"
          disabled={disabled || !hasRoom}
          onClick={() => add({ kind: "wait", ms: WAIT_MS })}
        >
          {say.aWait}
        </button>
        {!inLoop && (
          <button
            type="button"
            className="settings-window__button"
            disabled={disabled || !hasRoom}
            onClick={() => add({ kind: "app", action: "app.next_page" })}
          >
            {say.goSomewhere}
          </button>
        )}
        <RecordButton
          hasRoom={hasRoom}
          disabled={disabled}
          onKey={(key, join) => add({ kind: "keys", keys: [key], holdMs: null }, join)}
          onRefused={setRefused}
        />
      </div>
      {/* There before it says anything: a screen reader only reads what comes into it. */}
      <p className="editor__note" role="status">
        {refused !== null && say[refused]}
      </p>
      <MacroMeter steps={steps} />
    </>
  );
}
