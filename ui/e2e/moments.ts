import type { Page } from "@playwright/test";

/**
 * When something that never ends changes how the page looks, drawings included, in the second that comes after twenty of
 * them: each one is a picture that has to be drawn again. They are in milliseconds from the first, and nothing is waited for:
 * each animation is put where it would be then, from the moment it began.
 */
export const momentsOf = (page: Page): Promise<{ moments: number[]; animations: number }> =>
  page.evaluate(async () => {
    const roots: (Document | ShadowRoot)[] = [document];
    for (const each of document.querySelectorAll("*")) if (each.shadowRoot !== null) roots.push(each.shadowRoot);
    const all = [...new Set(roots.flatMap((root) => root.getAnimations()))].filter((each) => each.effect?.getComputedTiming().iterations === Infinity);
    await Promise.all(all.map((each) => each.ready));
    const began = all.map((each) => Number(each.startTime));
    all.forEach((each) => each.pause());
    const from = Math.floor(Number(document.timeline.currentTime)) + 20_000;
    const how = () =>
      all
        .map(({ effect }) => {
          const { target, pseudoElement } = effect as KeyframeEffect;
          const { transform, opacity } = getComputedStyle(target!, pseudoElement);
          return `${transform} ${opacity}`;
        })
        .join();
    const moments: number[] = [];
    let before: string | null = null;
    // Between two milliseconds, where no step is.
    for (let at = -0.5; at < 1000; at += 1) {
      all.forEach((each, i) => (each.currentTime = from + at - began[i]));
      const now = how();
      if (before !== null && now !== before) moments.push(at);
      before = now;
    }
    return { moments: moments.map((at) => at - moments[0]), animations: all.length };
  });
