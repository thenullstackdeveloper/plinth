import { useEffect, useId, useRef, useState } from "react";

import { actionSummary } from "../../actionSummary";
import type { EditAction, EditButton, EditorImage, EditProblem, EditTemplate, Launcher, Reason } from "../../adapters/panelApi";
import { stateName, whyAbsent } from "../../buttonAction";
import type { WhyNotThere } from "../../buttonPlaces";
import type { Gesture } from "../../editorRules";
import { useSay } from "../../keyNames";
import { ReasonText } from "../ReasonText";
import { WithNames } from "../WithNames";
import { useLanguage, useLanguageNames } from "../../texts";
import { ActionPicker } from "./ActionPicker";
import { ButtonIcon } from "./ButtonIcon";
import { CopyPaste } from "./CopyPaste";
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
  /** What was copied last, null for nothing yet. */
  copied?: EditAction | null;
  onCopy: (action: EditAction) => void;
  /** Why it was not taken away or moved. */
  refused?: Reason | { why: WhyNotThere } | null;
  onRemove: () => void;
}

/** A language without its region: `en` for `en-GB`. */
const baseOf = (tag: string) => tag.split("-")[0];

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
  copied = null,
  onCopy,
  refused = null,
  onRemove,
}: ButtonCardProps) {
  const say = useSay();
  const name = calledAs(button, say);
  const [gesture, setGesture] = useState<Gesture>("tap");
  const id = useId();
  const field = useRef<HTMLInputElement>(null);
  const language = useLanguage();
  const languageName = useLanguageNames();
  const isNameless = button.label.trim() === "" && button.tap === null;
  // A new one is written its name first.
  useEffect(() => {
    if (isNameless) field.current?.focus();
    // Only as it is drawn: the card of another button is another one.
  }, []);
  /** How many times something was pasted: what was being chosen gives way to it. */
  const [pasted, setPasted] = useState(0);
  const hasValue = button.shows && button.label.includes("{value}");
  const absent = whyAbsent(button, launchers, say, saved);
  return (
    <section className="editor-card" aria-label={name}>
      <div className="editor__field editor-card__top">
        <ButtonIcon image={image} />
        <label htmlFor={id}>{say.name}</label>
        <input
          ref={field}
          id={id}
          type="text"
          className="editor__name"
          value={button.label}
          disabled={readOnly}
          aria-describedby={hasValue ? `${id}-value` : undefined}
          onChange={(event) => onChange({ ...button, label: event.target.value }, `name:${button.id}`)}
        />
        <button type="button" className="settings-window__button" disabled={readOnly} onClick={onRemove}>
          {say.removeButton}
        </button>
      </div>
      {hasValue && (
        <p id={`${id}-value`} className="editor__hint">
          {say.valueIs}
        </p>
      )}
      {button.labelLanguage !== null && baseOf(button.labelLanguage) !== baseOf(language) && (
        <p className="editor__hint">{say.notInYours(languageName(language), languageName(button.labelLanguage))}</p>
      )}
      {button.changesEveryLanguage && <p className="editor__hint">{say.keysByLanguage}</p>}
      {absent !== null && (
        <p className="editor__hint">
          <WithNames text={absent} />
        </p>
      )}
      <GestureTabs template={template} button={button} gesture={gesture} onGesture={setGesture}>
        <ActionPicker
          key={`${gesture}/${pasted}`}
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
        <CopyPaste
          key={gesture}
          template={template}
          button={button}
          gesture={gesture}
          copied={copied}
          disabled={readOnly}
          onCopy={onCopy}
          onPaste={(action) => {
            setPasted(pasted + 1);
            onChange({ ...button, [gesture]: action });
          }}
        />
      </GestureTabs>
      {button.faces.length > 0 && (
        <div className="editor-card__faces">
          <h3 id={`faces-${button.id}`}>{say.eachState}</h3>
          <ul aria-labelledby={`faces-${button.id}`}>
            {button.faces.map(({ value, label, tap }) => (
              <li key={value}>
                {stateName(value, say)}: {label !== null && `${label} — `}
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
      {refused !== null && (
        <p className="editor__problem" role="alert">
          {"why" in refused ? say[refused.why] : <ReasonText reason={refused} />}
        </p>
      )}
    </section>
  );
}
