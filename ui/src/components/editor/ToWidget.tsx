import { useId } from "react";

import type { EditButton } from "../../adapters/panelApi";
import { useSay } from "../../keyNames";
import { lostAsWidget, lostAtLimits } from "../../widgets";

export interface ToWidgetProps {
  /** A button that shows the CPU or the memory as a text. */
  button: EditButton;
  /** Whether it is only to be read. */
  readOnly: boolean;
  onConvert: () => void;
}

/** What makes a widget of a button, and what goes with it: only what that button has, said before it is pressed. */
export function ToWidget({ button, readOnly, onConvert }: ToWidgetProps) {
  const say = useSay();
  const id = useId();
  const { looks, says, sends } = lostAtLimits(button);
  // What it says or sends past a limit is said apart: it is not seen in how the button looks now.
  const lost = lostAsWidget(button).filter((one) => one !== "limits" || looks);
  const stops = says && sends ? say.saysAndSendsAtLimit : says ? say.saysAtLimit : sends ? say.sendsAtLimit : null;
  return (
    <div className="to-widget">
      <p id={id} className="editor__hint">
        {[say.canBeWidget, lost.length > 0 && say.losesAsWidget(lost.map((one) => say.lostAsWidget[one])), stops, button.reads?.ownPace && say.readAsWidget].filter(Boolean).join(" ")}
      </p>
      <button type="button" className="settings-window__button" aria-describedby={id} disabled={readOnly} onClick={onConvert}>
        {say.toWidget}
      </button>
    </div>
  );
}
