import type { TemplateChoice } from "../../adapters/panelApi";
import { useTexts } from "../../texts";
import { Sign } from "../editor/Signs";
import { ReasonText } from "../ReasonText";

/** What a row says of its template, and what it asks for. */
interface TemplateRowProps {
  template: TemplateChoice;
  /** Whether it is one of the user's. */
  own: boolean;
  /** Whether it is the one on the panel. */
  onPanel: boolean;
  /** Whether the panel is locked, so no other template goes on it. */
  locked: boolean;
  onPut: () => void;
  onEdit: () => void;
  onDuplicate: () => void;
}

/** A template of the list, and what can be done with it: with one that cannot be on the panel, nothing until it is mended. */
export function TemplateRow({ template, onPanel, locked, onPut, onEdit, onDuplicate }: TemplateRowProps) {
  const { library: texts } = useTexts();
  const { label, game, applications, problem } = template;
  const about = [game, applications.length > 0 ? texts.usedBy(applications) : ""].filter((text) => text !== "");
  return (
    <li className="template-row" data-on-panel={onPanel || undefined}>
      <div className="template-row__what">
        <span className="settings-window__label">{label}</span>
        {about.length > 0 && <span className="settings-window__hints">{about.join(" · ")}</span>}
        {problem !== null && (
          <p className="settings-window__problem">
            <ReasonText reason={problem} />
          </p>
        )}
      </div>
      {onPanel && (
        <>
          <span className="template-row__mark">{texts.onPanel}</span>
          <button type="button" className="settings-window__button" aria-label={texts.editOne(label)} onClick={onEdit}>
            {texts.edit}
          </button>
        </>
      )}
      {!onPanel && problem === null && (
        <button
          type="button"
          className="settings-window__button"
          aria-label={texts.putOne(label)}
          disabled={locked}
          onClick={onPut}
        >
          {texts.put}
        </button>
      )}
      <button
        type="button"
        className="template-row__tool"
        aria-label={texts.duplicateOne(label)}
        title={texts.duplicate}
        disabled={problem !== null}
        onClick={onDuplicate}
      >
        <Sign name="copy" />
      </button>
    </li>
  );
}
