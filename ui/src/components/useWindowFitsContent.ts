import { type RefObject, useEffect } from "react";
import { fitSettingsWindow } from "../adapters/panelApi";

/**
 * Asks for a window as tall as the settings of the panel need, when they need more than it has, and
 * again when what they say changes. The applications are a list, which scrolls: they ask for nothing.
 * The line at the foot comes and goes, so its height is not asked for.
 */
export function useWindowFitsContent(main: RefObject<HTMLElement | null>): void {
  useEffect(() => {
    if (main.current === null) return;
    const page = main.current;
    let asked = 0;
    const look = () => {
      const body = page.querySelector(".settings-window__body");
      if (body === null) return;
      const over = Math.max(...[body, ...body.children].map((part) => part.scrollHeight - part.clientHeight));
      const foot = page.querySelector(".settings-window__foot")?.getBoundingClientRect().height ?? 0;
      const height = Math.ceil(window.innerHeight + over - foot);
      if (over <= 0 || height <= window.innerHeight || height === asked) return;
      asked = height;
      // Without it, it scrolls.
      fitSettingsWindow(height).catch(() => {});
    };
    look();
    const changes = new MutationObserver(look);
    changes.observe(page, { childList: true, characterData: true, subtree: true });
    return () => changes.disconnect();
  }, [main]);
}
