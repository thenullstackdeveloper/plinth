import { expect, test } from "@playwright/test";

import type { EditAction } from "../src/adapters/panelApi";
import { NO_LOOK } from "../src/look";
import { CATALOGUES } from "../src/texts";
import { LANGUAGES } from "../src/texts/languages";
import { metered, openMetered, small, tabs } from "./editorWidgets";
import { windowsLetters } from "./windowsLetters";

// The settings window as it opens: here it does not grow with what is in it.
test.use({ viewport: { width: 1040, height: 660 } });

const KEYS: EditAction = { kind: "keys", keys: ["ctrl+shift+esc"] };
/** A widget as it is added, which does nothing, and with one and with all of its gestures. */
const DOES = {
  "no gesture": { tap: null, longPress: null, doubleTap: null },
  "one gesture": { tap: KEYS, longPress: null, doubleTap: null },
  "three gestures": { tap: KEYS, longPress: KEYS, doubleTap: { kind: "app", action: "app.home" } },
} as const;

for (const { tag } of LANGUAGES) {
  for (const isWindows of [false, true]) {
    test(`the tabs of a widget are whole in the window as it opens, in ${tag}${isWindows ? ", with the letters of Windows" : ""}`, async ({ context }) => {
      // And with the tone that has the longest name.
      const [tone] = Object.entries(CATALOGUES[tag].editor.tones).sort(([, a], [, b]) => b.length - a.length)[0];
      const toned = { ...DOES["no gesture"], look: { ...NO_LOOK, tone: tone as keyof typeof CATALOGUES.en.editor.tones } };
      for (const [what, its] of Object.entries({ ...DOES, [`the tone ${tone}`]: toned })) {
        const page = await context.newPage();
        await openMetered(page, metered({ radar: its }), tag);
        if (isWindows) {
          const { family, css } = windowsLetters();
          await page.addStyleTag({ content: `${css}\n* { font-family: ${family}, sans-serif !important; }` });
        }
        await page.evaluate(() => document.fonts.ready);
        await small(page, "radar").click();
        await expect(tabs(page)).toHaveCount(5);
        const wrong = await page.locator(".editor-gestures").evaluate((row) => {
          const main = row.closest(".editor__main")!;
          const room = main.getBoundingClientRect().left + main.clientLeft + main.clientWidth - parseFloat(getComputedStyle(main).paddingRight);
          const textOf = (one: Element) => {
            const range = document.createRange();
            range.selectNodeContents(one);
            return range.getBoundingClientRect();
          };
          const all = [...row.querySelectorAll<HTMLElement>('[role="tab"]')];
          // What a key does may be cut, as in any other button; a name and the words of Plinth may not.
          const whole = all.flatMap((tab) => [...tab.children].filter((one, at) => at === 0 || one.hasAttribute("data-whole")) as HTMLElement[]);
          const tops = new Set(all.map((tab) => Math.round(tab.getBoundingClientRect().top)));
          return [
            ...all.flatMap((tab) => {
              const over = tab.getBoundingClientRect().right - room;
              return over > 0.5 ? [`«${tab.textContent}» goes out by ${over.toFixed(1)} px`] : [];
            }),
            ...whole.flatMap((one) => {
              const [text, its] = [textOf(one), one.getBoundingClientRect()];
              const over = Math.max(text.right - its.right, text.bottom - its.bottom - 2, one.scrollWidth - one.clientWidth);
              return over > 0.5 ? [`«${one.textContent}» is cut by ${over.toFixed(1)} px`] : [];
            }),
            // What is under a name may go on in another line, and the name may not.
            ...all.map((tab) => tab.children[0]).flatMap((name) => (name.getBoundingClientRect().height > 30 ? [`«${name.textContent}» is broken`] : [])),
            ...(main.scrollWidth > main.clientWidth ? [`it scrolls across by ${main.scrollWidth - main.clientWidth} px`] : []),
            ...(tops.size > 1 ? [`they are in ${tops.size} lines`] : []),
          ];
        });
        expect.soft(wrong, `${what}, in ${tag}`).toEqual([]);
        await page.close();
      }
    });
  }
}
