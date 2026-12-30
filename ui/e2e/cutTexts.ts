/**
 * The texts under `root` that are not whole on screen. The box of a `Range` is the one of all its
 * letters, also those that an ellipsis takes the place of, which `scrollWidth` may not count. It is
 * looked at word by word: where the spaces are kept, the one that ends a line may hang out of it. The
 * label of a button that hides it is not on screen. It runs in the page, so it only uses what is in it.
 */
export function cutTextsIn(root: Element): string[] {
  const cut: string[] = [];
  const texts = document.createTreeWalker(root, NodeFilter.SHOW_TEXT);
  while (texts.nextNode()) {
    const text = texts.currentNode;
    if (text.textContent?.trim() === "") continue;
    if (text.parentElement?.closest(".plinth-visually-hidden")) continue;
    const words = [...(text.textContent ?? "").matchAll(/\S+/g)].map((word) => {
      const range = document.createRange();
      range.setStart(text, word.index);
      range.setEnd(text, word.index + word[0].length);
      return range;
    });
    const limits = [new DOMRect(0, 0, window.innerWidth, window.innerHeight)];
    for (let element = text.parentElement; element !== null; element = element.parentElement) {
      if (getComputedStyle(element).overflow !== "visible") limits.push(element.getBoundingClientRect());
    }
    // Half a pixel of rounding across, and two down: the box of a text is taller than its letters. It
    // is also taller than its line in the font of Windows, and more so the larger the label is.
    const inLine = parseFloat(getComputedStyle(text.parentElement!).lineHeight) || Infinity;
    const down = 2 + Math.max(0, (words[0].getClientRects()[0].height - inLine) / 2);
    const whole = words
      .map((word) => word.getBoundingClientRect())
      .every((letters) =>
        limits.every(
          (limit) =>
            letters.left >= limit.left - 0.5 &&
            letters.right <= limit.right + 0.5 &&
            letters.top >= limit.top - down &&
            letters.bottom <= limit.bottom + down,
        ),
      );
    if (!whole) cut.push(text.textContent ?? "");
  }
  return cut;
}
