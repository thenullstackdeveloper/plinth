import { useLayoutEffect, useRef, useState } from "react";

import type { Location } from "../adapters/panelApi";
import { dotsFit } from "../indicator";

/**
 * The strip at the top of the sidebar: where the view on screen sits in its
 * deck. One dot per page with the current one highlighted, or a counter
 * like `3/12` when the dots do not fit the strip's measured width; nothing
 * with a single page. It only informs: it takes no touch and no key, and
 * swiping, Back and Home already move. Screen readers read it as one image
 * with its label; what it draws is hidden from them.
 */
export function SidebarIndicator({ location }: { location: Location }) {
  const strip = useRef<HTMLDivElement>(null);
  const [width, setWidth] = useState<number | null>(null);
  useLayoutEffect(() => {
    // Before the first paint, and again on every render: a theme may change
    // the sidebar's width. The same value does not render again.
    if (strip.current) setWidth(strip.current.clientWidth);
  });

  const { pageIndex, pageCount } = location;
  if (pageCount <= 1) return <div ref={strip} className="sidebar-indicator" />;

  const dots = width === null || dotsFit(pageCount, width);
  return (
    <div ref={strip} className="sidebar-indicator" role="img" aria-label={`Page ${pageIndex + 1} of ${pageCount}`}>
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
