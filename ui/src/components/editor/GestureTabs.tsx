import type { ReactNode } from "react";

import { actionSummary } from "../../actionSummary";
import type { EditButton, EditTemplate } from "../../adapters/panelApi";
import { shownFace } from "../../buttonStates";
import { GESTURES, type Gesture, whyNot } from "../../editorRules";
import { useSay } from "../../keyNames";

/** A tab of the card: the widget of the button, a gesture, or how the button looks. */
export type CardTab = "widget" | Gesture | "look";

export interface GestureTabsProps {
  template: EditTemplate;
  button: EditButton;
  /** The state of the button that is chosen, or null for the button itself. */
  face?: number | null;
  /** The tab shown. */
  gesture: CardTab;
  onGesture: (tab: CardTab) => void;
  /** What the gesture shown does or how the button looks, to change it. */
  children: ReactNode;
}

/** Any key: a gesture that does not take one takes nothing. */
const A_KEY = { kind: "keys" as const, keys: ["a"] };

/**
 * The three gestures of a button, each with what it does in a line, and how it looks, as they are in the state
 * chosen; before them, its widget, if it has one. A gesture that cannot be changed there says why in place of what is in `children`.
 */
export function GestureTabs({ template, button, face = null, gesture, onGesture, children }: GestureTabsProps) {
  const say = useSay();
  const names = { widget: say.widgetTab, tap: say.tapTab, longPress: say.longPressTab, doubleTap: say.doubleTapTab, look: say.lookTab };
  const isGesture = gesture !== "look" && gesture !== "widget";
  const why = !isGesture ? null : whyNot(button, gesture, A_KEY, face);
  const shown = shownFace(button, face);
  /** What a gesture does that is the same in every state. */
  const readOnly = face !== null && isGesture && gesture !== "tap" ? shown[gesture] : undefined;
  const { tone, style } = shown.look;
  const isPlain = Object.keys(style).length === 0;
  const look = tone !== null ? say.tones[tone] : isPlain ? say.lookOfTemplate : say.lookOfItsOwn;
  const hasWidget = button.widget != null;
  return (
    <>
      <div className="editor-gestures" role="tablist" aria-label={say.cardParts} data-many={hasWidget || undefined}>
        {hasWidget && (
          <button type="button" role="tab" className="editor-gestures__one" aria-selected={gesture === "widget"} onClick={() => onGesture("widget")}>
            <span>{names.widget}</span>
          </button>
        )}
        {GESTURES.map((one) => (
          <button
            key={one}
            type="button"
            role="tab"
            className="editor-gestures__one"
            aria-selected={one === gesture}
            aria-disabled={whyNot(button, one, A_KEY, face) !== null || undefined}
            onClick={() => onGesture(one)}
          >
            <span>{names[one]}</span> <span className="editor-gestures__does" data-whole={shown[one] === null || undefined}>{actionSummary(shown[one], template, say)}</span>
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
          <span className="editor-gestures__does" data-whole title={look}>
            {look}
          </span>
        </button>
      </div>
      <div className="editor-gestures__panel" role="tabpanel" aria-label={names[gesture]}>
        {/* Its line in the tab may be cut, and here it is only read. */}
        {readOnly !== undefined && <p className="editor-card__does">{actionSummary(readOnly, template, say)}</p>}
        {why === null ? children : <p className="editor__hint">{say[why]}</p>}
      </div>
    </>
  );
}
