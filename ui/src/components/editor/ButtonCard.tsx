import { useState } from "react";

import { actionSummary } from "../../actionSummary";
import type { EditButton, EditorImage, EditProblem, EditTemplate, Launcher, Reason } from "../../adapters/panelApi";
import { whyAbsent } from "../../buttonAction";
import type { Gesture } from "../../editorRules";
import { useSay } from "../../keyNames";
import { ReasonText } from "../ReasonText";
import { ActionPicker } from "./ActionPicker";
import { ButtonIcon } from "./ButtonIcon";
import { calledAs } from "./EditorPanel";
import { GestureTabs } from "./GestureTabs";

export interface ButtonCardProps {
  template: EditTemplate;
  button: EditButton;
  image: EditorImage | undefined;
  /** What a button can open. */
  launchers: Launcher[];
  /** The template as it is saved, when `template` may have changes. */
  saved?: EditTemplate | null;
  /** Whether it is only to be read. */
  readOnly: boolean;
  /** What is wrong with it. */
  problem?: (Reason & Partial<Pick<EditProblem, "gesture" | "step">>) | null;
  /** The button as it is after a change; `join` says that it goes on with the change before. */
  onChange: (button: EditButton, join?: string) => void;
}

/** A button, with what each of its gestures does and how, to change it. */
export function ButtonCard({
  template,
  button,
  image,
  launchers,
  saved,
  readOnly,
  problem = null,
  onChange,
}: ButtonCardProps) {
  const say = useSay();
  const name = calledAs(button);
  const [gesture, setGesture] = useState<Gesture>("tap");
  const absent = whyAbsent(button, launchers, say, saved);
  return (
    <section className="editor-card" aria-label={name}>
      <h2 className="editor-card__name">
        <ButtonIcon image={image} />
        {name}
      </h2>
      {absent !== null && <p className="editor__hint">{absent}</p>}
      <GestureTabs template={template} button={button} gesture={gesture} onGesture={setGesture}>
        <ActionPicker
          key={gesture}
          template={template}
          button={button}
          gesture={gesture}
          launchers={launchers}
          disabled={readOnly}
          faultyStep={(problem?.gesture ?? gesture) === gesture ? problem?.step : null}
          onChange={(action, join) => onChange({ ...button, [gesture]: action }, join)}
        />
        {gesture === "longPress" && button.longPress !== null && (
          <p className="editor__hint">{say.longPressAt(template.longPressMs)}</p>
        )}
        {gesture === "doubleTap" && button.doubleTap !== null && (
          <p className="editor__hint">{say.doubleTapWaits(template.doubleTapMs)}</p>
        )}
      </GestureTabs>
      {button.faces.length > 0 && (
        <div className="editor-card__faces">
          <h3 id={`faces-${button.id}`}>{say.eachState}</h3>
          <ul aria-labelledby={`faces-${button.id}`}>
            {button.faces.map(({ value, label, tap }) => (
              <li key={value}>
                {value}: {label !== null && `${label} — `}
                {actionSummary(tap ?? button.tap, template, say)}
              </li>
            ))}
          </ul>
        </div>
      )}
      {problem !== null && (
        <p className="editor__problem">
          <ReasonText reason={problem} />
        </p>
      )}
    </section>
  );
}
