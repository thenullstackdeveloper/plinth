/**
 * The texts that go on in another line and are for one: the name of a setting, of a row or of a section, a choice, a tab,
 * what a button says, and what is said under a setting. What explains something in a sentence of its own may take more,
 * and so may a name the user gave. It runs in the page.
 */
export function wrappedIn(root: Element): string[] {
  const ONE_LINE = [
    ".settings-window__menu-item",
    ".settings-window__label",
    ".settings-window__title",
    ".settings-window__option",
    ".settings-window__setting > .settings-window__hints",
    ".settings-window__button",
    ".look-panel__label",
    ".look-panel__check",
    ".editor-choices__one",
    ".library__group",
    "[role=tab]",
  ].join(", ");
  const wrapped: string[] = [];
  const texts = document.createTreeWalker(root, NodeFilter.SHOW_TEXT);
  while (texts.nextNode()) {
    const text = texts.currentNode;
    const { parentElement } = text;
    if (!text.textContent?.trim() || !parentElement?.closest(ONE_LINE) || parentElement.closest(".plinth-visually-hidden, .panel-miniature")) continue;
    if (!parentElement.checkVisibility({ visibilityProperty: true })) continue;
    const range = document.createRange();
    range.selectNodeContents(text);
    const tops = new Set([...range.getClientRects()].filter(({ width }) => width > 0).map(({ top }) => Math.round(top)));
    if (tops.size > 1) wrapped.push(text.textContent.trim());
  }
  // The two things that are said of the size of the keys are one line.
  const [line, fits] = ["#key-size-hint", "#fit-hint"].map((id) => root.querySelector(id)?.getBoundingClientRect().top);
  if (line !== undefined && fits !== undefined && Math.round(line) !== Math.round(fits)) wrapped.push("#key-size-hint and #fit-hint");
  return wrapped;
}
