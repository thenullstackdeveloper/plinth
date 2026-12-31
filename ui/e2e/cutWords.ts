import type { Page } from "@playwright/test";

import { CATALOGUES } from "../src/texts";
import type { UiLanguage } from "../src/texts/languages";

/** Every text there is in `part` of a catalogue, but those that are made with a name. */
const textsIn = (part: unknown): string[] =>
  typeof part === "string" ? [part] : typeof part === "object" && part !== null ? Object.values(part).flatMap(textsIn) : [];

/**
 * The texts of Plinth that end in an ellipsis, wherever else they are whole: only a name that people give, and what a button
 * does, may be cut. A choice of a list too, which is cut where there is no more room for it.
 */
export async function cutWords(page: Page): Promise<string[]> {
  const { editor, ...rest } = CATALOGUES[(await page.locator("html").getAttribute("lang")) as UiLanguage];
  const { lock, mouse, switchSide, quit } = editor;
  return page.evaluate(
    ([texts, does]) => {
      const cut: string[] = [];
      for (const one of document.querySelectorAll<HTMLElement>("main *, dialog[open] *")) {
        if (!one.checkVisibility({ visibilityProperty: true }) || one.closest(".panel-miniature, .editor-panel, option") !== null) continue;
        if (one instanceof HTMLSelectElement) {
          const text = one.selectedOptions[0]?.text ?? "";
          const alone = one.cloneNode() as HTMLSelectElement;
          alone.append(new Option(text));
          alone.style.cssText = "position: absolute; width: auto; max-width: none; flex: none";
          one.after(alone);
          const over = alone.getBoundingClientRect().width - one.getBoundingClientRect().width;
          alone.remove();
          if (over > 0.5 && texts.includes(text)) cut.push(text);
        } else if (getComputedStyle(one).textOverflow === "ellipsis" && one.scrollWidth > one.clientWidth) {
          const text = (one.textContent ?? "").trim();
          const isDone = does.includes(text) && one.closest(".editor-gestures__does, .editor-list__does") !== null;
          if (texts.includes(text) && !isDone) cut.push(text);
        }
      }
      return [...new Set(cut)];
    },
    [textsIn({ editor, ...rest }), [lock, mouse, switchSide, quit]] as [string[], string[]],
  );
}
