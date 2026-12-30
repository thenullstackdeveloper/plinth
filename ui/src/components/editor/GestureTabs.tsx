import type { ReactNode } from "react";

import { actionSummary } from "../../actionSummary";
import type { EditButton, EditTemplate } from "../../adapters/panelApi";
import { GESTURES, type Gesture, whyNot } from "../../editorRules";
import { useSay } from "../../keyNames";

/** A tab of the card: a gesture, or how the button looks. */
export type CardTab = Gesture | "look";

export interface GestureTabsProps {
  template: EditTemplate;
  button: EditButton;
  /** The tab shown. */
  gesture: CardTab;
  onGesture: (tab: CardTab) => void;
  /** What the gesture shown does or how the button looks, to change it. */
  children: ReactNode;
}

/** Any key: a gesture that does not take one takes nothing. */
const A_KEY = { kind: "keys" as const, keys: ["a"] };

/**
 * The three gestures of a button, each with what it does in a line, and how it looks. A gesture the button
 * cannot have says why in place of what is in `children`.
 */
export function GestureTabs({ template, button, gesture, onGesture, children }: GestureTabsProps) {
  const say = useSay();
  const names = { tap: say.tapTab, longPress: say.longPressTab, doubleTap: say.doubleTapTab, look: say.lookTab };
  const why = gesture === "look" ? null : whyNot(button, gesture, A_KEY);
  const { tone, style } = button.look;
  const isPlain = Object.keys(style).length === 0;
  const look = tone !== null ? say.tones[tone] : isPlain ? say.lookOfTemplate : say.lookOfItsOwn;
  return (
    <>
      <div className="editor-gestures" role="tablist" aria-label={say.cardParts}>
        {GESTURES.map((one) => (
          <button
            key={one}
            type="button"
            role="tab"
            className="editor-gestures__one"
            aria-selected={one === gesture}
            aria-disabled={whyNot(button, one, A_KEY) !== null || undefined}
            onClick={() => onGesture(one)}
          >
            <span>{names[one]}</span> <span className="editor-gestures__does">{actionSummary(button[one], template, say)}</span>
          </button>
        ))}
        <button
          type="button"
          role="tab"
          className="editor-gestures__one"
          aria-selected={gesture === "look"}
          onClick={() => onGesture("look")}
        >
          <span>{names.look}</span>{" "}
          <span className="editor-gestures__does" title={look}>
            {look}
          </span>
        </button>
      </div>
      <div className="editor-gestures__panel" role="tabpanel" aria-label={names[gesture]}>
        {why === null ? children : <p className="editor__hint">{say[why]}</p>}
      </div>
    </>
  );
}
