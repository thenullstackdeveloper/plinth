import { useLayoutEffect, useRef, useState } from "react";

import type { Location } from "../adapters/panelApi";
import { dotsFit, trailText } from "../indicator";
import { type Texts, useTexts } from "../texts";

/** What a `SidebarIndicator` is drawn from. */
export interface SidebarIndicatorProps {
  /** Where the view on screen sits: its page and page count, the open folders and the page's name. */
  location: Location;
  /** The language of the names in it, if the template says it. */
  language?: string | null;
}

/** Where the view sits, for a screen reader: the open folders, the page and its name. */
function placeText({ pageIndex, pageCount, trail, pageName }: Location, where: Texts["panel"]["where"]): string {
  const page = pageIndex + 1;
  if (trail.length === 0) {
    return pageName === null ? where.page(page, pageCount) : where.pageNamed(page, pageCount, pageName);
  }
  const path = trail.map((crumb) => crumb.name).join(" › ");
  if (pageCount > 1) {
    return pageName === null
      ? where.folderPage(path, page, pageCount)
      : where.folderPageNamed(path, page, pageCount, pageName);
  }
  return pageName === null ? where.folder(path) : where.folderNamed(path, pageName);
}

/**
 * The strip at the top of the sidebar: where the view on screen sits.
 *
 * At the root, one dot per page with the current one highlighted, or a
 * counter like `3/12` when the dots do not fit the strip's measured width;
 * nothing with a single page. Inside a folder, the path of open folders,
 * `Raid › Marks`, then ` · 2/3` when the folder has more than one page; a
 * path too long for the strip loses its outer folders first, `… › Marks`, so
 * the current folder always shows. Rust resolves each folder's name (its
 * `name`, or its id); the strip only draws it.
 *
 * It only informs: it takes no touch and no key, and swiping, Back and Home
 * already move. Screen readers read it as one image with its label, the
 * page's `name` included; what it draws is hidden from them.
 */
export function SidebarIndicator({ location, language }: SidebarIndicatorProps) {
  const { where } = useTexts().panel;
  const strip = useRef<HTMLDivElement>(null);
  const [width, setWidth] = useState<number | null>(null);
  const [path, setPath] = useState<string | null>(null);

  const { pageIndex, pageCount, trail, pageName } = location;
  const names = trail.map((crumb) => crumb.name);
  const counter = pageCount > 1 ? ` · ${pageIndex + 1}/${pageCount}` : "";

  useLayoutEffect(() => {
    // Before the first paint, and again on every render: a theme may change
    // the sidebar's width. The same value does not render again.
    const el = strip.current;
    if (!el) return;
    setWidth(el.clientWidth);
    if (names.length === 0) return;
    // Each candidate path is measured in a hidden probe with the strip's
    // type, and the probe goes away once the path is chosen.
    const probe = document.createElement("span");
    probe.setAttribute("aria-hidden", "true");
    Object.assign(probe.style, {
      position: "absolute",
      width: "0",
      height: "0",
      overflow: "hidden",
      visibility: "hidden",
      whiteSpace: "nowrap",
    });
    el.append(probe);
    const fits = (text: string) => {
      probe.textContent = text;
      return probe.scrollWidth <= el.clientWidth;
    };
    setPath(trailText(names, counter, fits));
    probe.remove();
  });


  if (names.length > 0) {
    // Until the first measure, the whole path.
    const shown = path ?? trailText(names, counter, () => true);
    return (
      <div ref={strip} className="sidebar-indicator" role="img" aria-label={placeText(location, where)}>
        {/* Not even the last folder fits: cut at the end. */}
        <span
          className="sidebar-indicator__path"
          lang={language ?? undefined}
          dir="auto"
          aria-hidden="true"
          style={{ minWidth: 0, overflow: "hidden", textOverflow: "ellipsis" }}
        >
          {shown}
        </span>
      </div>
    );
  }

  if (pageCount <= 1) return <div ref={strip} className="sidebar-indicator" />;

  const dots = width === null || dotsFit(pageCount, width);
  return (
    <div
      ref={strip}
      className="sidebar-indicator"
      role="img"
      aria-label={placeText(location, where)}
    >
      {dots ? (
        <span className="sidebar-indicator__dots" aria-hidden="true">
          {Array.from({ length: pageCount }, (_, i) => (
            <span key={i} className="sidebar-indicator__dot" data-current={i === pageIndex ? "true" : undefined} />
          ))}
        </span>
      ) : (
        <span className="sidebar-indicator__counter" aria-hidden="true">
          {`${pageIndex + 1}/${pageCount}`}
        </span>
      )}
    </div>
  );
}
