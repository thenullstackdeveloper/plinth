/**
 * Letters that take what those of Segoe UI, the font of Windows, take on any computer with Arial: as tall over the line
 * they stand on and under it, and as wide as its boldest, for its texts and for its numbers. `wider` is how much they are
 * made of that, 1 for the same.
 */
export function windowsLetters(wider = 1): { family: string; css: string } {
  const family = `AsWindows${Math.round(wider * 100)}`;
  const face = (weights: string, ...names: string[]) =>
    `@font-face { font-family: ${family}; font-weight: ${weights}; src: ${names.map((name) => `local("${name}")`).join(", ")}; ` +
    `ascent-override: 107.9%; descent-override: 25.1%; line-gap-override: 0%; size-adjust: ${wider * 100}%; }`;
  return { family, css: `${face("100 600", "Arial Bold", "Arial-BoldMT")}\n${face("700 900", "Arial Black", "Arial-Black", "Segoe UI Black")}` };
}

/** Which boxes of the letters of `key` go over its drawing, though the letters themselves do not. It runs in the page, so it uses nothing from here. */
export function lettersOverDrawing(key: Element): string[] {
  const drawing = [...key.querySelectorAll("*")].find((each) => each.shadowRoot !== null)?.getBoundingClientRect();
  if (drawing === undefined) return ["there is no drawing"];
  return [...key.querySelectorAll(".plinth-button__value, .plinth-button__label")].flatMap((text) => {
    const range = document.createRange();
    range.selectNodeContents(text);
    // A line that is cut whole is not seen.
    const end = text.getBoundingClientRect().bottom;
    const lines = [...range.getClientRects()].filter((box) => (box.top + box.bottom) / 2 < end);
    const isOver = lines.some((box) => box.left < drawing.right && box.right > drawing.left && box.top < drawing.bottom && box.bottom > drawing.top);
    return isOver ? [`the box of «${text.textContent}» is over the drawing`] : [];
  });
}
