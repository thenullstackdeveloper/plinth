import { useEffect, useRef, useState } from "react";

import type { ComponentDto } from "../adapters/panelApi";
import { useTexts } from "../texts";
import { PanelButton } from "./PageView";
import { PanelDialog } from "./PanelDialog";

/** The dialog's two buttons, as panel buttons: Quit takes the red of `color.quit.*`, whatever the one that asked looks like. */
const CANCEL: ComponentDto = { id: "quit_cancel", label: null, actionKind: "app", appAction: null, enabled: true, row: 0, col: 0 };
const CONFIRM: ComponentDto = { id: "quit_confirm", label: null, actionKind: "app", appAction: "quit", enabled: true, row: 0, col: 1 };

/**
 * How long the question takes no answer: the second tap of a double one on the Quit under it would close Plinth, or
 * take the question away before it is read.
 */
const DEAF_MS = 300;

/**
 * Whether what presses now began once the question had been there for `DEAF_MS`: with a pointer or a key, as it
 * went down, so that neither one that is held nor a slow second tap counts. Each finger and each key has its own
 * time, whatever the others do meanwhile.
 */
function useListening(): () => boolean {
  const [shownAt] = useState(() => performance.now());
  /** When what is pressing now went down. Every press comes with a lift or with a click, which say it first. */
  const wentDownAt = useRef(shownAt);
  useEffect(() => {
    /** When each pointer that is down went down, by its id, and each key, by its name. */
    const [pointers, keys] = [new Map<number, number>(), new Map<string, number>()];
    /** The last key that went down or was let go: the one a click with no pointer is of. */
    let key = "";
    const pointerDown = (event: PointerEvent) => pointers.set(event.pointerId, performance.now());
    // One that was down before the question is as old as it.
    const pointerUp = (event: PointerEvent) => {
      wentDownAt.current = pointers.get(event.pointerId) ?? shownAt;
      pointers.delete(event.pointerId);
    };
    const keyDown = (event: KeyboardEvent) => {
      key = event.key;
      if (!event.repeat) keys.set(key, performance.now());
      else if (!keys.has(key)) keys.set(key, shownAt);
    };
    const keyUp = (event: KeyboardEvent) => {
      const was = event.key;
      const since = keys.get(was);
      key = was;
      // Space presses right after it is let go. It may be down again by then.
      window.setTimeout(() => keys.get(was) === since && keys.delete(was), 0);
    };
    // What has neither, as a screen reader, presses at once.
    const click = () => (wentDownAt.current = keys.get(key) ?? performance.now());
    const all = [["pointerdown", pointerDown], ["pointerup", pointerUp], ["pointercancel", pointerUp], ["keydown", keyDown], ["keyup", keyUp], ["click", click]] as [string, EventListener][];
    all.forEach(([name, on]) => window.addEventListener(name, on, true));
    return () => all.forEach(([name, on]) => window.removeEventListener(name, on, true));
  }, [shownAt]);
  return () => wentDownAt.current - shownAt >= DEAF_MS;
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
 * touch outside the box cancels (`PanelDialog`), once it has been there for a
 * moment (`useListening`). Escape cancels at any time, if the window has the keyboard.
 */
export function QuitDialog(props: QuitDialogProps) {
  const { quit } = useTexts().panel;
  const isListening = useListening();
  const cancel = () => isListening() && props.onCancel();
  const { onCancel } = props;
  // Nobody asks and leaves with it: it needs no wait.
  useEffect(() => {
    const down = (event: KeyboardEvent) => {
      if (event.key === "Escape") onCancel();
    };
    window.addEventListener("keydown", down);
    return () => window.removeEventListener("keydown", down);
  }, [onCancel]);
  return (
    <PanelDialog title={quit.title} text={quit.text} onOutside={cancel}>
      <PanelButton component={CANCEL} label={quit.cancel} allowImage={false} onPress={cancel} />
      <PanelButton component={CONFIRM} label={quit.confirm} allowImage={false} onPress={() => isListening() && props.onConfirm()} />
    </PanelDialog>
  );
}
