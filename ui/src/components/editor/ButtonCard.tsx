import { actionSummary, onlyKey, withKey } from "../../actionSummary";
import type { EditButton, EditorImage, EditTemplate, Reason } from "../../adapters/panelApi";
import { useTexts } from "../../texts";
import { ReasonText } from "../ReasonText";
import { ButtonIcon } from "./ButtonIcon";
import { calledAs } from "./EditorPanel";
import { KeyField } from "./KeyField";

export interface ButtonCardProps {
  template: EditTemplate;
  button: EditButton;
  image: EditorImage | undefined;
  /** Whether it is only to be read. */
  readOnly: boolean;
  /** What is wrong with it. */
  problem?: Reason | null;
  /** The button as it is after a change. */
  onChange: (button: EditButton) => void;
}

/** A button and what it does when it is tapped, to change its key. */
export function ButtonCard({ template, button, image, readOnly, problem = null, onChange }: ButtonCardProps) {
  const { editor: say } = useTexts();
  const name = calledAs(button);
  const { tap } = button;
  const key = onlyKey(tap);
  return (
    <section className="editor-card" aria-label={name}>
      <h2 className="editor-card__name">
        <ButtonIcon image={image} />
        {name}
      </h2>
      {tap !== null && key !== null && (
        <KeyField
          key={button.id}
          keys={key}
          disabled={readOnly}
          onKeys={(keys) => onChange({ ...button, tap: withKey(tap, keys) })}
        />
      )}
      {(key === null || tap?.kind !== "keys") && (
        <p className="editor-card__does">{actionSummary(tap, template, say)}</p>
      )}
      {problem !== null && (
        <p className="editor__problem">
          <ReasonText reason={problem} />
        </p>
      )}
    </section>
  );
}
