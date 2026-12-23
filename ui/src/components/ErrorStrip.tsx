import { useState } from "react";

import type { ActionError } from "../actionError";
import { createPointerPress } from "../pointerPress";
import { over } from "./PageView";

/** What an `ErrorStrip` shows and answers to. */
export interface ErrorStripProps {
  /** Its two lines: what did not work, and what Plinth was trying and why it could not. */
  error: ActionError;
  /** The strip was tapped: it goes away. */
  onDismiss: () => void;
}

/**
 * Why the last press, change of page or load failed, on a strip that floats
 * over the bottom of the page: it moves and resizes no key, covers less than
 * a row of them and leaves the sidebar free. Each line is cut with an
 * ellipsis. A tap anywhere on it dismisses it, as the finger or the mouse
 * lifts, as every panel button presses (`TemplateErrorCard` says why), and
 * presses nothing under it. It does not take the focus, since the panel
 * never does.
 */
export function ErrorStrip({ error, onDismiss }: ErrorStripProps) {
  const [pointers] = useState(createPointerPress);
  return (
    <div
      className="error-strip"
      role="alert"
      onPointerDown={(e) => {
        if (e.button === 0) pointers.down(e.pointerId);
      }}
      onPointerUp={(e) => {
        if (pointers.up(e.pointerId, e.pointerType !== "touch" || over(e))) onDismiss();
      }}
      onPointerCancel={(e) => pointers.cancel(e.pointerId)}
      onPointerLeave={(e) => {
        if (e.pointerType !== "touch") pointers.cancel(e.pointerId);
      }}
    >
      <p className="error-strip__title">{error.title}</p>
      <p className="error-strip__reason">{error.reason}</p>
    </div>
  );
}
