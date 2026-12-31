import { type PointerEvent, type ReactNode, type RefObject, useId, useRef, useState } from "react";

import { createPointerPress } from "../pointerPress";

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

/** What the panel asks, and what a touch outside the box answers. */
export interface PanelDialogProps {
  title: string;
  text: string;
  /** The dialog's buttons, as panel buttons. */
  children: ReactNode;
  /** A touch went down and lifted outside the box. */
  onOutside: () => void;
}

/**
 * A question over the whole panel. Its layer answers only a pointer that went
 * down on it and lifts on it, never a click, so the lift and the click of the
 * touch that opened it answer nothing. It takes no focus, as the panel
 * window never does, and no Escape by itself.
 */
export function PanelDialog(props: PanelDialogProps) {
  const [pointers] = useState(createPointerPress);
  const box = useRef<HTMLDivElement>(null);
  const title = useId();
  const text = useId();
  return (
    <div
      className="panel-dialog-layer"
      onPointerDown={(e) => {
        if (e.button === 0 && e.target === e.currentTarget) pointers.down(e.pointerId);
      }}
      onPointerUp={(e) => {
        if (pointers.up(e.pointerId, liftedOnLayer(e, box))) props.onOutside();
      }}
      onPointerCancel={(e) => pointers.cancel(e.pointerId)}
    >
      <div
        ref={box}
        className="panel-dialog"
        role="alertdialog"
        aria-modal="true"
        aria-labelledby={title}
        aria-describedby={text}
      >
        <p id={title} className="panel-dialog__title">
          {props.title}
        </p>
        <p id={text} className="panel-dialog__text">
          {props.text}
        </p>
        <div className="panel-dialog__buttons">{props.children}</div>
      </div>
    </div>
  );
}
