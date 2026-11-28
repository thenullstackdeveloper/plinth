import type { TemplateError } from "../adapters/panelApi";

/**
 * Why a template picked in the tray did not load: its name and the
 * validator's message, exactly as Rust sent them. Only `Close` dismisses it,
 * and it does not take the focus, since the panel never does.
 */
export function TemplateErrorCard({ error, onClose }: { error: TemplateError; onClose: () => void }) {
  return (
    <div className="template-error-card" role="alert">
      <p className="template-error-card__title">`{error.name}` did not load</p>
      <p className="template-error-card__message">{error.message}</p>
      <button type="button" className="plinth-button template-error-card__close" onClick={onClose}>
        Close
      </button>
    </div>
  );
}
