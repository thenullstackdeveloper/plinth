import type { ComponentDto, TemplateError } from "../adapters/panelApi";
import { useAsItCame, useTexts } from "../texts";
import { PanelButton } from "./PageView";
import { WithNames } from "./WithNames";

/** Close, as a panel button: it closes as the pointer lifts, as every panel button presses. */
const CLOSE: ComponentDto = { id: "template_error_close", label: null, actionKind: "app", appAction: null, enabled: true, row: 0, col: 0 };

/** What a `TemplateErrorCard` shows and answers to. */
export interface TemplateErrorCardProps {
  /** The template's name and the validator's message, as Rust sent them. */
  error: TemplateError;
  /** `Close` was pressed: the card goes away. */
  onClose: () => void;
}

/**
 * Why a template picked in the tray did not load, or was not all deleted
 * once the settings were closed: its name and the validator's message, as Rust sent them, with the names in them as code. Only `Close` dismisses it,
 * and it does not take the focus, since the panel never does. `Close` is a
 * panel button, so it closes on the lift of a finger or a mouse, not on the
 * browser's click: on a Windows touch screen the first tap after a swipe
 * brings no click.
 */
export function TemplateErrorCard({ error, onClose }: TemplateErrorCardProps) {
  const { panel, library } = useTexts();
  const texts = panel.templateError;
  const { deleting } = error;
  const title = useAsItCame(error, () => (deleting === undefined ? texts.title(error.name) : library.deleteOne(`\`${error.name}\``)));
  const still = useAsItCame(error, () => (deleting === undefined || deleting.length === 0 ? "" : library.stillUsed(deleting)));
  const close = useAsItCame(error, () => texts.close);
  return (
    <div className="template-error-card" role="alert">
      <div className="template-error-card__words">
        <p className="template-error-card__title">
          <WithNames text={title} />
        </p>
        <div className="template-error-card__reason">
          <p className="template-error-card__message">
            <WithNames text={still === "" ? error.message : `${still} ${error.message}`} />
          </p>
          {error.original !== null && (
            <p className="template-error-card__original" lang="en">
              <WithNames text={error.original} />
            </p>
          )}
        </div>
      </div>
      <div className="template-error-card__close">
        <PanelButton component={CLOSE} label={close} allowImage={false} onPress={() => onClose()} />
      </div>
    </div>
  );
}
