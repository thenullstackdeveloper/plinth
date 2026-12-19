import { type CSSProperties, type PointerEvent, type RefObject, useId, useLayoutEffect, useRef, useState } from "react";

import type { ComponentDto } from "../adapters/panelApi";
import { createPointerPress } from "../pointerPress";
import { PanelButton } from "./PageView";

/** The dialog's two buttons, as panel buttons: Quit takes Quit's fixed colours. */
const CANCEL: ComponentDto = { id: "quit_cancel", label: "Cancel", actionKind: "app", appAction: null, enabled: true, row: 0, col: 0 };
const CONFIRM: ComponentDto = { id: "quit_confirm", label: "Quit", actionKind: "app", appAction: "quit", enabled: true, row: 0, col: 1 };

/**
 * Whether `event` lifted on the dimmed layer itself, not on the box. A mouse
 * or a pen lifts on what is under it; a finger's lift reaches the element it
 * went down on wherever it lifts, so for a finger only the point tells.
 */
function liftedOnLayer(event: PointerEvent<HTMLDivElement>, box: RefObject<HTMLDivElement | null>): boolean {
  if (event.target !== event.currentTarget) return false;
  if (event.pointerType !== "touch" || box.current === null) return true;
  const r = box.current.getBoundingClientRect();
  const over = event.clientX >= r.left && event.clientX <= r.right && event.clientY >= r.top && event.clientY <= r.bottom;
  return !over;
}

/** What a `QuitDialog` answers to. */
export interface QuitDialogProps {
  /** `Quit` was pressed: quitting is confirmed. */
  onConfirm: () => void;
  /** `Cancel` was pressed, or a touch went down and lifted outside the box. */
  onCancel: () => void;
}

/**
 * "Quit Plinth?", over the whole panel. `Quit` confirms and `Cancel` or a
 * touch outside the box cancels: the buttons are panel buttons and the
 * layer answers only a pointer that went down on it and lifts on it, never
 * a click, so the lift and the click of the touch that opened it answer
 * nothing. No Escape and no focus: the panel window never takes either.
 */
export function QuitDialog(props: QuitDialogProps) {
  const [pointers] = useState(createPointerPress);
  const box = useRef<HTMLDivElement>(null);
  const title = useId();
  const text = useId();
  // The height of a sidebar button on screen, so the dialog's buttons are
  // as large as Quit there; the width comes from the theme in panel.css.
  const [buttonHeight, setButtonHeight] = useState<number | null>(null);
  useLayoutEffect(() => {
    const sidebarButton = box.current?.closest(".panel")?.querySelector(".sidebar > button");
    if (sidebarButton) setButtonHeight(sidebarButton.getBoundingClientRect().height);
  }, []);
  const sized = buttonHeight === null ? undefined : ({ "--quit-dialog-button-height": `${buttonHeight}px` } as CSSProperties);
  return (
    <div
      className="quit-dialog-layer"
      onPointerDown={(e) => {
        if (e.button === 0 && e.target === e.currentTarget) pointers.down(e.pointerId);
      }}
      onPointerUp={(e) => {
        if (pointers.up(e.pointerId, liftedOnLayer(e, box))) props.onCancel();
      }}
      onPointerCancel={(e) => pointers.cancel(e.pointerId)}
    >
      <div
        ref={box}
        className="quit-dialog"
        role="alertdialog"
        aria-modal="true"
        aria-labelledby={title}
        aria-describedby={text}
        style={sized}
      >
        <p id={title} className="quit-dialog__title">
          Quit Plinth?
        </p>
        <p id={text} className="quit-dialog__text">
          The panel closes and stops sending keys.
        </p>
        <div className="quit-dialog__buttons">
          <PanelButton component={CANCEL} label="Cancel" allowImage={false} onPress={() => props.onCancel()} />
          <PanelButton component={CONFIRM} label="Quit" allowImage={false} onPress={() => props.onConfirm()} />
        </div>
      </div>
    </div>
  );
}
