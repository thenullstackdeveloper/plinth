/** A size of the window, inside its frame, in CSS pixels. */
export type WindowSize = { width: number; height: number };

/** The texts that are one line: the name of a thing, what a button or a tab says, a choice. The rest are read in more. */
const ONE_LINE = [
  ".settings-window__menu-item",
  ".settings-window__label",
  ".settings-window__title",
  ".settings-window__option",
  ".settings-window__setting > .settings-window__hints",
  ".settings-window__button",
  ".look-panel__label",
  ".look-panel__check",
  ".look-panel__like",
  ".editor-choices__one",
  ".library__group",
  '[role="tab"]',
].join(", ");
/** What is a list, of as many things as the user has: it scrolls, and asks for no more window. */
const LISTS =
  ".settings-window__applications, .library__groups, .editor__tabs, .editor-list, .step-list, .key-picker__groups, .icon-picker__icons, .page-tree, .gone-dialog__list";
/** What goes over its end, into the margin beside it, before anything has to be scrolled. */
const SPILLS = ".editor-gestures";
/** What says how wide it has to be at least, in `data-least`: the template in small, for its buttons to be easily pressed. */
const LEAST = "[data-least]";
/** The panel in small, which is as large as it is. */
const IN_SMALL = ".panel-miniature, .editor-panel";
/** Nothing of Plinth needs a window this wide. */
const WIDEST = 5000;

const isScroller = (part: Element, way: "overflowX" | "overflowY") => ["auto", "scroll"].includes(getComputedStyle(part)[way]);

/** The parts of `page` that are looked at for its size: the open dialogs too, which are over it. */
function partsOf(page: HTMLElement) {
  const all = [...page.querySelectorAll<HTMLElement>("*")].filter((part) => part.closest(IN_SMALL) === null && part.checkVisibility());
  const scrollers = all.filter((part) => !part.matches(`${LISTS}, input, select, textarea, .settings-window__foot`));
  return {
    lines: all.filter((part) => part.matches(ONE_LINE)),
    short: [...page.querySelectorAll<HTMLElement>(LEAST)].filter((part) => part.checkVisibility()),
    across: scrollers.filter((part) => part.matches(SPILLS) || isScroller(part, "overflowX")),
    down: scrollers.filter((part) => isScroller(part, "overflowY")),
  };
}
type Parts = ReturnType<typeof partsOf>;

/** Whether what `line` says goes on in another one. What is beside it, as the two things said of the size of the keys, is of the same line. */
function isWrapped(line: Element): boolean {
  const isHints = line.matches(".settings-window__hints");
  const texts = document.createTreeWalker(line, NodeFilter.SHOW_TEXT);
  let first: number | null = null;
  while (texts.nextNode()) {
    const range = document.createRange();
    range.selectNodeContents(texts.currentNode);
    // Each text of a tab or of a button has a line of its own.
    if (!isHints) first = null;
    for (const { top, width } of range.getClientRects()) {
      if (width === 0) continue;
      first ??= Math.round(top);
      if (Math.round(top) !== first) return true;
    }
  }
  return false;
}

const isShort = (part: HTMLElement): boolean => part.offsetWidth < Number(part.dataset.least);

/** What is wrong in `parts` for want of width: what goes on in another line, is less wide than it has to be, or has to be scrolled across. */
const narrowIn = ({ lines, short, across }: Parts): Set<Element> =>
  new Set([...lines.filter(isWrapped), ...short.filter(isShort), ...across.filter((part) => part.scrollWidth > part.clientWidth)]);

/**
 * The size the window needs for all that is in `page`, never smaller than it is: as wide as its texts need, up to `most`, for
 * those that are one line not to go on in another; and as tall as it is then, but for the line at the foot, which comes and goes.
 * The page is tried in other widths and left as it was, with nothing painted in between.
 */
export function neededSize(page: HTMLElement, most = Infinity): WindowSize {
  const parts = partsOf(page);
  const { width: styled } = page.style;
  const scrolled = [page, ...page.querySelectorAll("*")]
    .filter(({ scrollTop, scrollLeft }) => scrollTop > 0 || scrollLeft > 0)
    .map((part) => [part, part.scrollTop, part.scrollLeft] as const);
  const narrowAt = (width: number) => {
    page.style.width = `${width}px`;
    return narrowIn(parts);
  };
  try {
    let width = window.innerWidth;
    const here = width < most ? narrowIn(parts) : new Set<Element>();
    if (here.size > 0) {
      let enough = Math.min(most, WIDEST);
      // What no width mends, as a very long name of the user, does not count.
      const always = enough > width ? narrowAt(enough) : here;
      // But what is still too small in all there is takes all there is.
      const isAllTaken = parts.short.some((part) => always.has(part));
      const isFine = (narrow: Set<Element>) => [...narrow].every((part) => always.has(part));
      if (!isAllTaken && isFine(here)) enough = width;
      for (let less = width; !isAllTaken && enough - less > 1; ) {
        const between = Math.floor((less + enough) / 2);
        if (isFine(narrowAt(between))) enough = between;
        else less = between;
      }
      width = enough;
      page.style.width = `${width}px`;
    }
    const over = Math.max(0, ...parts.down.map((part) => part.scrollHeight - part.clientHeight));
    const foot = page.querySelector(".settings-window__foot")?.getBoundingClientRect().height ?? 0;
    return { width, height: Math.max(window.innerHeight, Math.ceil(window.innerHeight + over - foot)) };
  } finally {
    page.style.width = styled;
    for (const [part, down, across] of scrolled) part.scrollTo({ top: down, left: across, behavior: "instant" });
  }
}
