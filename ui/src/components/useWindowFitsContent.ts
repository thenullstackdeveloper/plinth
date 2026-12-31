import { type RefObject, useEffect } from "react";
import { fitSettingsWindow, onSettingsRoom } from "../adapters/panelApi";
import { areReadsPending, onReadsEnded } from "../adapters/reads";
import { neededSize, type WindowSize } from "../neededSize";
import { subscription } from "../subscription";

/** Painted, or a moment later: a window that is not shown yet may paint nothing. */
const PAINT_MS = 100;
/** The fields that are written in. */
const WRITTEN = 'textarea, input:not([type="checkbox"], [type="radio"], [type="color"])';

/** Calls `then` once the next picture is to be painted. */
function nextPicture(then: () => void): void {
  let isDone = false;
  const once = () => {
    if (isDone) return;
    isDone = true;
    cancelAnimationFrame(picture);
    clearTimeout(timer);
    then();
  };
  const picture = requestAnimationFrame(once);
  const timer = setTimeout(once, PAINT_MS);
}

/** What a page knows of the display its window is on: another one like it has the same room. */
const displayNow = () => [screen.availWidth, screen.availHeight, devicePixelRatio].join();

/**
 * Asks for a window as large as what is in it needs, both ways, as it opens, which is what it waits for to be shown, and again
 * when what it says changes and needs more. It asks once for each thing that is done: when nothing is left to come from Rust and
 * nothing has changed for two pictures. And not while something is being written, nor while the mouse is down: what is
 * being pressed would go from under it. Where there may be more room than before, it asks again for what it needs.
 */
export function useWindowFitsContent(main: RefObject<HTMLElement | null>): void {
  useEffect(() => {
    if (main.current === null) return;
    const page = main.current;
    let turn = 0;
    /** The last size asked for: none until the window has been given one. */
    let asked: WindowSize | null = null;
    /** The most its display lets it have across, once Rust has said it, and which display that was. */
    let most: { width: number; display: string } | null = null;
    let written: Element | null = null;
    let isPressed = false;

    const look = () => {
      // Each of these looks again as it ends. What is not drawn has no size.
      const isWriting = written !== null && written === document.activeElement;
      if (areReadsPending() || isWriting || isPressed || page.clientWidth === 0) return;
      if (most?.display !== displayNow()) most = null;
      const size = neededSize(page, most?.width);
      const isEnough = size.width <= window.innerWidth && size.height <= window.innerHeight;
      const isAsked = size.width === asked?.width && size.height === asked.height;
      if (asked !== null && (isEnough || isAsked)) return;
      asked = size;
      const mine = turn;
      fitSettingsWindow(size).then(
        (width) => {
          if (typeof width !== "number" || width >= size.width) return;
          // How tall it has to be depends on it: it is asked again, and nothing has changed yet.
          most = { width, display: displayNow() };
          asked = null;
          if (mine === turn) look();
        },
        // Without it, it scrolls.
        () => {},
      );
    };
    const lookSoon = () => {
      const mine = ++turn;
      const ifStill = (then: () => void) => () => void (mine === turn && then());
      nextPicture(ifStill(() => nextPicture(ifStill(look))));
    };
    lookSoon();

    const changes = new MutationObserver(lookSoon);
    changes.observe(page, { childList: true, characterData: true, subtree: true, attributeFilter: ["open"] });
    const stopReads = onReadsEnded(lookSoon);
    const leaving = new AbortController();
    const on = (name: string, handler: (event: Event) => void, capture = true) =>
      window.addEventListener(name, handler, { capture, signal: leaving.signal });
    on("input", ({ target }) => {
      if (target instanceof Element && target.matches(WRITTEN)) written = target;
    });
    on("focusout", ({ target }) => {
      if (target !== written) return;
      written = null;
      lookSoon();
    });
    on("pointerdown", () => {
      isPressed = true;
    });
    const letGo = () => {
      if (!isPressed) return;
      isPressed = false;
      lookSoon();
    };
    // The list of a `select` is another window, which may keep the end of the press that opened it: what is chosen in it
    // ends it too, and so does the mouse once it goes by with nothing down.
    for (const end of ["pointerup", "mouseup", "pointercancel", "dragend", "change"]) on(end, letGo);
    on("pointermove", (event) => void ((event as PointerEvent).buttons === 0 && letGo()));
    // Left with the mouse down, its end is of another window; and back in this one it is over.
    for (const name of ["blur", "focus"]) on(name, ({ target }) => void (target === window && letGo()));
    const again = () => {
      asked = null;
      most = null;
      lookSoon();
    };
    const listening = onSettingsRoom(again);
    // What was told before this was listening, as the window opened, was not heard: what has been asked for is asked for again.
    void listening.then(() => void (asked !== null && again()), () => {});
    const stopRoom = subscription(listening);
    on("focus", ({ target }) => void (target === window && again()));
    return () => {
      turn += 1;
      changes.disconnect();
      stopReads();
      stopRoom();
      leaving.abort();
    };
  }, [main]);
}
