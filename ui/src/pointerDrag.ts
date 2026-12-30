import { type PointerEvent, useEffect, useRef, useState } from "react";

/** How far the pointer goes before it drags, in pixels: less is a press. */
const FAR = 6;

export interface PointerDrag<T> {
  /** What `target` would drag, by its id; null for nothing. */
  from: (target: Element) => string | null;
  /** What is at a point of the window, to be dropped on; null for nowhere. */
  over: (x: number, y: number, id: string) => T | null;
  drop: (id: string, at: T) => void;
}

/**
 * Dragging with a finger, a pen or the mouse, for a container that takes `props`: what is dragged, and where it
 * would fall. The browser's own dragging does not work with a finger. Esc leaves everything as it was.
 */
export function usePointerDrag<T>({ from, over, drop }: PointerDrag<T>) {
  const [dragged, setDragged] = useState<{ id: string; at: T | null } | null>(null);
  const start = useRef<{ id: string; x: number; y: number; pointer: number } | null>(null);
  const isDragging = dragged !== null;

  const stop = () => {
    start.current = null;
    setDragged(null);
  };
  useEffect(() => {
    if (!isDragging) return;
    const cancel = (event: KeyboardEvent) => {
      if (event.key !== "Escape") return;
      event.preventDefault();
      event.stopPropagation();
      stop();
    };
    window.addEventListener("keydown", cancel, true);
    return () => window.removeEventListener("keydown", cancel, true);
  }, [isDragging]);

  return {
    dragged: dragged?.id ?? null,
    at: dragged?.at ?? null,
    props: {
      onPointerDown(event: PointerEvent<HTMLElement>) {
        const id = event.button === 0 && event.isPrimary ? from(event.target as Element) : null;
        start.current = id === null ? null : { id, x: event.clientX, y: event.clientY, pointer: event.pointerId };
      },
      onPointerMove(event: PointerEvent<HTMLElement>) {
        const from = start.current;
        if (from === null || from.pointer !== event.pointerId) return;
        if (!isDragging) {
          if (Math.hypot(event.clientX - from.x, event.clientY - from.y) < FAR) return;
          // The click that ends a drag is of the container then, and presses nothing in it.
          event.currentTarget.setPointerCapture?.(event.pointerId);
        }
        setDragged({ id: from.id, at: over(event.clientX, event.clientY, from.id) });
      },
      onPointerUp(event: PointerEvent<HTMLElement>) {
        const from = start.current;
        if (isDragging && from !== null) {
          const at = over(event.clientX, event.clientY, from.id);
          if (at !== null) drop(from.id, at);
        }
        stop();
      },
      onPointerCancel: stop,
    },
  };
}
