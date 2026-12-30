import { type PointerEvent, useEffect, useRef, useState } from "react";

/** How far the pointer goes before it drags, in pixels: less is a press. */
const FAR = 6;
/** How often what is dragged over scrolls while it is held near an end, in milliseconds. */
const SCROLL_MS = 40;

export interface PointerDrag<T> {
  /** What `target` would drag, by its id; null for nothing. */
  from: (target: Element) => string | null;
  /** What is at a point of the window, to be dropped on; null for nowhere. */
  over: (x: number, y: number, id: string) => T | null;
  /** Scrolls what is under a point near its end, a little each time; whether it did. */
  scroll?: (x: number, y: number) => boolean;
  drop: (id: string, at: T) => void;
  /** It ended with nothing dropped: with Esc, or on nowhere. */
  onLeave?: (id: string) => void;
}

/**
 * Dragging with a finger, a pen or the mouse, for a container that takes `props`: what is dragged, and where it
 * would fall. The browser's own dragging does not work with a finger. Esc leaves everything as it was.
 */
export function usePointerDrag<T>({ from, over, scroll, drop, onLeave }: PointerDrag<T>) {
  const [dragged, setDragged] = useState<{ id: string; at: T | null } | null>(null);
  const start = useRef<{ id: string; x: number; y: number; pointer: number } | null>(null);
  const isDragging = dragged !== null;
  /** Where the pointer is now, and what to ask then: held still, nothing else says it. */
  const now = useRef({ x: 0, y: 0, over, scroll });
  now.current = { ...now.current, over, scroll };

  const stop = () => {
    start.current = null;
    setDragged(null);
  };
  const leave = () => {
    const id = start.current?.id;
    stop();
    if (id !== undefined) onLeave?.(id);
  };
  useEffect(() => {
    if (!isDragging) return;
    const cancel = (event: KeyboardEvent) => {
      if (event.key !== "Escape") return;
      event.preventDefault();
      event.stopPropagation();
      leave();
    };
    const scrolls = setInterval(() => {
      const { x, y, over, scroll } = now.current;
      const id = start.current?.id;
      if (id !== undefined && scroll?.(x, y)) setDragged({ id, at: over(x, y, id) });
    }, SCROLL_MS);
    window.addEventListener("keydown", cancel, true);
    return () => {
      clearInterval(scrolls);
      window.removeEventListener("keydown", cancel, true);
    };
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
        now.current = { ...now.current, x: event.clientX, y: event.clientY };
        setDragged({ id: from.id, at: over(event.clientX, event.clientY, from.id) });
      },
      onPointerUp(event: PointerEvent<HTMLElement>) {
        const from = start.current;
        if (isDragging && from !== null) {
          const at = over(event.clientX, event.clientY, from.id);
          if (at === null) return leave();
          drop(from.id, at);
        }
        stop();
      },
      onPointerCancel: () => (isDragging ? leave() : stop()),
    },
  };
}
