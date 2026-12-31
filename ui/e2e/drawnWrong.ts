/**
 * What is wrong with how the window is drawn, a line for each thing: what goes out of the window or of what
 * holds it, a text that is cut and is whole nowhere else, two things one over the other, and what scrolls and
 * should not. It runs in the page, so it only uses what is in it.
 */
export function drawnWrong(): string[] {
  /** What may scroll, and which way. */
  const SCROLLS: Record<string, "across" | "down"> = {
    ".editor__tabs": "across",
    ".editor-list": "down",
    ".step-list": "down",
    ".key-picker__groups": "down",
    ".icon-picker__icons": "down",
    ".page-tree": "down",
    ".library__groups": "down",
    ".gone-dialog__list": "down",
  };
  const CONTROLS = 'button, input, select, textarea, [role="tab"]';
  const wrong: string[] = [];
  type Box = { left: number; top: number; right: number; bottom: number };
  type Thing = { box: Box; element: Element; text: string | null; name: string };

  const scrollOf = (element: Element) =>
    Object.entries(SCROLLS).find(([selector]) => element.matches(selector))?.[1] ?? null;
  const clips = (element: Element) => {
    const { overflowX, overflowY } = getComputedStyle(element);
    return overflowX !== "visible" || overflowY !== "visible";
  };
  const isEllipsis = (element: Element) => getComputedStyle(element).textOverflow === "ellipsis" && clips(element);
  const isSeen = (element: Element) => {
    const { width, height } = element.getBoundingClientRect();
    return width > 1 && height > 1 && element.checkVisibility({ visibilityProperty: true });
  };
  const said = (text: string | null) => (text ?? "").replace(/\s+/g, " ").trim();
  const classOf = (element: Element) => {
    const [first] = element.classList;
    return first === undefined ? element.tagName.toLowerCase() : `.${first}`;
  };
  const nameOf = (element: Element) => {
    const label = element.getAttribute("aria-label") ?? (element as HTMLInputElement).labels?.[0]?.textContent;
    // What holds many things is called by its class alone.
    const own = element.matches(CONTROLS) || element.childElementCount === 0 ? element.textContent : "";
    const text = said(label ?? own).slice(0, 70);
    return text === "" ? classOf(element) : `${classOf(element)} «${text}»`;
  };
  /** What holds `element`, from the nearest: a dialog is over everything, and nothing around it cuts it. */
  const around = (element: Element) => {
    const all: Element[] = [];
    for (let one: Element | null = element; one !== null && one !== document.body; one = one.parentElement) {
      all.push(one);
      if (one.tagName === "DIALOG") break;
    }
    return all;
  };

  const elements = [...document.body.querySelectorAll<HTMLElement>("*")].filter(
    (element) => element instanceof HTMLElement && isSeen(element) && element.closest("option") === null,
  );
  const things: Thing[] = elements
    .filter((element) => element.matches(CONTROLS))
    .map((element) => ({ element, box: element.getBoundingClientRect(), text: null, name: nameOf(element) }));
  const texts = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT);
  while (texts.nextNode()) {
    const node = texts.currentNode;
    const element = node.parentElement;
    const text = said(node.textContent);
    if (element === null || text === "" || element.closest("select, script, style") !== null || !isSeen(element)) continue;
    const range = document.createRange();
    range.selectNodeContents(node);
    const name = `the text «${text.slice(0, 70)}» of ${classOf(element)}`;
    for (const box of range.getClientRects()) things.push({ element, box, text, name });
  }

  // --- Out of the window, or of what holds it ---
  const page = { left: 0, top: 0, right: innerWidth, bottom: innerHeight };
  const px = (many: number) => `${Math.round(many * 10) / 10} px`;
  for (const { box, element, text, name } of things) {
    // What scrolls, or ends in an ellipsis, is not out that way.
    let freeAcross = false;
    let freeDown = false;
    const out = (limit: Box, of: string, down: number) => {
      const over = [
        ...(freeAcross ? [] : [["left", limit.left - box.left, 0.5], ["right", box.right - limit.right, 0.5]]),
        ...(freeDown ? [] : [["top", limit.top - box.top, down], ["bottom", box.bottom - limit.bottom, down]]),
      ] as [string, number, number][];
      const most = over.filter(([, by, least]) => by > least);
      if (most.length > 0) wrong.push(`${name} goes out of ${of}: ${most.map(([side, by]) => `${side} ${px(by)}`).join(", ")}`);
      return most.length > 0;
    };
    let isOut = false;
    for (const holder of around(element)) {
      if (holder === element && text === null) continue;
      if (isEllipsis(holder)) freeAcross = true;
      const way = scrollOf(holder);
      if (way === "across") freeAcross = true;
      if (way === "down") freeDown = true;
      const isControl = holder.matches(CONTROLS);
      if (!isControl && !clips(holder)) continue;
      // The box of a text is taller than its letters, which is no matter but in a control, of a height of its own.
      isOut = out(holder.getBoundingClientRect(), nameOf(holder), isControl || text === null ? 0.5 : 2);
      // Once is enough: what is around it says the same.
      if (isOut) break;
    }
    if (!isOut) out(page, "the window", text === null ? 0.5 : 2);
  }

  // --- What is cut, and what scrolls ---
  const isShort = (element: HTMLElement) => isEllipsis(element) && element.scrollWidth > element.clientWidth;
  /** Everything that is read whole in the card or in the list, or in the title of something. */
  const whole = [
    ...[...document.querySelectorAll("[title]")].map((element) => element.getAttribute("title")),
    ...elements
      .filter((element) => element.closest(".editor-card, .editor-list") !== null)
      .filter((element) => !around(element).some((one) => isShort(one as HTMLElement)))
      .filter((element) => ![...element.querySelectorAll<HTMLElement>("*")].some(isShort))
      // The choices of a list that is closed are not read.
      .map((element) => (element.querySelector("select") !== null || element.matches("select") ? null : element.textContent)),
  ].map((text) => said(text).toLowerCase());
  const isWhole = (text: string) => whole.some((one) => one.includes(said(text).toLowerCase()));

  const pen = document.createElement("canvas").getContext("2d")!;
  /**
   * Whether all that goes over the end of `element` is the box of its letters, which in some fonts, as Segoe UI, is taller
   * than their line, and the letters themselves are inside.
   */
  const isOnlyTheirBox = (element: Element): boolean => {
    const texts = [...element.childNodes].filter((node) => (node.textContent ?? "").trim() !== "");
    if (texts.length === 0 || texts.some((node) => node.nodeType !== Node.TEXT_NODE)) return false;
    const { fontStyle, fontWeight, fontFamily, fontSize, overflowY, overflowClipMargin } = getComputedStyle(element);
    const box = element.getBoundingClientRect();
    // What is clipped may be drawn a little further than its box, which may be in small.
    const further = overflowY === "clip" ? (parseFloat(overflowClipMargin) || 0) * (box.height / (element as HTMLElement).offsetHeight) : 0;
    // But no further than what holds it lets be seen.
    const holders = around(element).slice(1).filter(clips).map((one) => one.getBoundingClientRect());
    const top = Math.min(box.top, Math.max(box.top - further, ...holders.map((one) => one.top)));
    const bottom = Math.max(box.bottom, Math.min(box.bottom + further, ...holders.map((one) => one.bottom)));
    // As large as this, a letter is measured to a part of a thousand of its size. At its own, Windows gives it in whole pixels
    // taken outwards, which can be one more than it has at each side.
    const LARGE = 1000;
    pen.font = `${fontStyle} ${fontWeight} ${LARGE}px ${fontFamily}`;
    const size = parseFloat(fontSize);
    return texts.every((node) => {
      const range = document.createRange();
      range.selectNodeContents(node);
      const lines = [...range.getClientRects()];
      const all = pen.measureText(node.textContent ?? "");
      const [inkOver, inkUnder] = [all.actualBoundingBoxAscent, all.actualBoundingBoxDescent].map((ink) => (ink / LARGE) * size);
      // The box of the letters is of whole pixels, over the line they stand on and under it.
      const [over, under] = [all.fontBoundingBoxAscent, all.fontBoundingBoxDescent].map((part) => Math.round((part / LARGE) * size));
      // It may be drawn at another size, as the panel in small is.
      return lines.every((line) => {
        const drawn = line.height / (over + under);
        const foot = line.top + over * drawn;
        return foot - inkOver * drawn >= top - 0.5 && foot + inkUnder * drawn <= bottom + 0.5;
      });
    });
  };

  const root = document.documentElement;
  if (root.scrollWidth > root.clientWidth || root.scrollHeight > root.clientHeight) wrong.push("the page scrolls");
  for (const element of elements) {
    if (element.matches("input, select") || !clips(element)) continue;
    const way = scrollOf(element);
    const { overflowX, overflowY } = getComputedStyle(element);
    for (const [direction, over, overflow] of [
      ["across", element.scrollWidth - element.clientWidth, overflowX],
      ["down", element.scrollHeight - element.clientHeight, overflowY],
    ] as const) {
      if (over <= 0 || way === direction || overflow === "visible") continue;
      if (direction === "across" && isEllipsis(element)) {
        if (!isWhole(element.textContent ?? "")) wrong.push(`${nameOf(element)} ends in an ellipsis by ${over} px, and is whole nowhere`);
      } else if (overflow === "auto" || overflow === "scroll") {
        wrong.push(`${nameOf(element)} scrolls ${direction}, by ${over} px`);
      } else if (over > 1 && !(direction === "down" && isOnlyTheirBox(element))) {
        // A pixel may be the rounding of its box.
        wrong.push(`${nameOf(element)} cuts what is in it ${direction}, by ${over} px`);
      }
    }
  }

  // What is in a field has no box of its own to be measured.
  for (const field of elements) {
    if (field instanceof HTMLSelectElement) {
      const text = field.selectedOptions[0]?.text ?? "";
      // The same one, as wide as what it shows.
      const alone = field.cloneNode() as HTMLSelectElement;
      alone.append(new Option(text));
      alone.removeAttribute("id");
      alone.style.cssText = "position: absolute; width: auto; max-width: none; flex: none";
      field.after(alone);
      const { width } = alone.getBoundingClientRect();
      alone.remove();
      const over = width - field.getBoundingClientRect().width;
      if (over > 0.5 && !isWhole(text)) wrong.push(`${nameOf(field)} cuts its choice «${text}» by ${px(over)}`);
    } else if (field instanceof HTMLInputElement && !["checkbox", "radio", "color"].includes(field.type)) {
      const text = field.value || field.placeholder;
      const { font, paddingLeft, paddingRight } = getComputedStyle(field);
      pen.font = font;
      const over = pen.measureText(text).width - (field.clientWidth - parseFloat(paddingLeft) - parseFloat(paddingRight));
      if (over > 0.5 && !isWhole(text)) wrong.push(`${nameOf(field)} cuts «${text}» by ${px(over)}`);
    }
  }

  // --- One over the other ---
  const inSight = things.flatMap((thing) => {
    let { left, top, right, bottom } = thing.box;
    // What a list holds is compared with the rest of it as if all of it were in sight.
    let list: { of: Element; box: Box } | null = null;
    for (const holder of around(thing.element)) {
      if (scrollOf(holder) !== null) list ??= { of: holder, box: { left, top, right, bottom } };
      if ((holder === thing.element && thing.text === null) || !clips(holder)) continue;
      const box = holder.getBoundingClientRect();
      left = Math.max(left, box.left);
      top = Math.max(top, box.top);
      right = Math.min(right, box.right);
      bottom = Math.min(bottom, box.bottom);
    }
    const sight = right > left && bottom > top ? { left, top, right, bottom } : null;
    return sight === null && list === null ? [] : [{ ...thing, sight, list }];
  });
  inSight.forEach((one, index) => {
    for (const other of inSight.slice(index + 1)) {
      if (one.element.contains(other.element) || other.element.contains(one.element)) continue;
      // The radio of a choice covers the label that is drawn for it.
      if ([[one, other], [other, one]].some(([{ element }, { element: said }]) => (element as HTMLInputElement).labels?.[0]?.contains(said))) continue;
      // What is under a dialog is under all of it.
      if (one.element.closest("dialog") !== other.element.closest("dialog")) continue;
      const isInOneList = one.list !== null && one.list.of === other.list?.of;
      const [a, b] = isInOneList ? [one.list?.box, other.list?.box] : [one.sight, other.sight];
      if (!a || !b) continue;
      const across = Math.min(a.right, b.right) - Math.max(a.left, b.left);
      const down = Math.min(a.bottom, b.bottom) - Math.max(a.top, b.top);
      // The lines of two texts may touch.
      if (across > 1 && down > (one.text === null && other.text === null ? 1 : 3)) {
        wrong.push(`${one.name} and ${other.name} are one over the other, ${px(across)} × ${px(down)}`);
      }
    }
  });
  return [...new Set(wrong)];
}
