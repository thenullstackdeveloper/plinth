import { useState } from "react";

import type { ActionError, Failed } from "../actionError";
import { createPointerPress } from "../pointerPress";
import { type Texts, useAsItCame, useTexts } from "../texts";
import { over } from "./PageView";
import { WithNames } from "./WithNames";

/** What an `ErrorStrip` shows and answers to. */
export interface ErrorStripProps {
  /** Its two lines: what did not work, and what Plinth was trying and why it could not. */
  error: ActionError;
  /** The strip was tapped: it goes away. */
  onDismiss: () => void;
}

/** The first line: what did not work, as the user knows it. */
function titleOf(failed: Failed, texts: Texts["panel"]["failed"]): string {
  switch (failed.what) {
    case "press":
      return texts.press(failed.button);
    case "page":
      return texts.page;
    case "load":
      return texts.load;
    case "plugin":
      return texts.plugin(failed.name);
  }
}

/**
 * Why the last press, change of page or load failed, or a plugin stopped, on a strip that floats
 * over the bottom of the page: it moves and resizes no key, covers less than
 * a row of them and leaves the sidebar free. Each line is cut with an
 * ellipsis. A tap anywhere on it dismisses it, as the finger or the mouse
 * lifts, as every panel button presses (`TemplateErrorCard` says why), and
 * presses nothing under it. It does not take the focus, since the panel
 * never does.
 */
export function ErrorStrip({ error, onDismiss }: ErrorStripProps) {
  const [pointers] = useState(createPointerPress);
  const { failed } = useTexts().panel;
  const title = useAsItCame(error, () => titleOf(error.failed, failed));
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
      <p className="error-strip__title">{title}</p>
      <p className="error-strip__reason">
        <WithNames text={error.reason} />
      </p>
    </div>
  );
}
