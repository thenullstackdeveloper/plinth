import { useEffect } from "react";

import { onPanelChanged, onTemplateError } from "../adapters/panelApi";
import { usePanelStore } from "../store/panelStore";
import { themeStyle } from "../theme";
import { Panel } from "./Panel";
import { TemplateErrorCard } from "./TemplateErrorCard";

/**
 * Keeps a subscription until the effect is cleaned up. `listen` resolves
 * later, so a cleanup before that unsubscribes as soon as it does.
 */
function subscription(subscribe: Promise<() => void>): () => void {
  let cancelled = false;
  let unlisten: (() => void) | null = null;
  void subscribe.then((stop) => {
    if (cancelled) stop();
    else unlisten = stop;
  });
  return () => {
    cancelled = true;
    unlisten?.();
  };
}

export function App() {
  const error = usePanelStore((s) => s.error);
  const load = usePanelStore((s) => s.load);
  const theme = usePanelStore((s) => s.view?.theme);
  const templateError = usePanelStore((s) => s.templateError);
  const showTemplateError = usePanelStore((s) => s.showTemplateError);
  const dismissTemplateError = usePanelStore((s) => s.dismissTemplateError);

  useEffect(() => {
    void load();
  }, [load]);

  // Redraw when Rust changes the panel on its own (a template picked in the
  // tray).
  useEffect(() => subscription(onPanelChanged(() => void load())), [load]);

  // Show why a template picked in the tray did not load. The panel keeps its
  // template, so nothing is asked again.
  useEffect(() => subscription(onTemplateError(showTemplateError)), [showTemplateError]);

  return (
    <main>
      <Panel />
      {error !== null && <p role="alert">{error}</p>}
      {templateError !== null && (
        <div className="template-error-layer" style={themeStyle(theme ?? {})}>
          <TemplateErrorCard error={templateError} onClose={dismissTemplateError} />
        </div>
      )}
    </main>
  );
}
